//! `dgd`: a small command-line tool for the Phase 1 Windows gate.
//!
//! ```text
//! dgd selfcheck                       memory locking, crash-dump settings, encrypted save
//! dgd passphrase                      print a generated 8-word passphrase
//! dgd new-keyfile <out.dgdkey>        write a new 256-bit keyfile
//! dgd demo <out.dgd> [keyfile]        save a protected sample (Bangla, Arabic, English)
//! dgd open <file.dgd> [keyfile]       open and summarise a document
//! dgd check                          check strength of a passphrase typed on stdin
//! dgd crash-test                     crash on purpose while holding a key (exit code 4474692)
//! ```
//!
//! The passphrase is read from the `DGD_PASSPHRASE` environment variable if
//! set, otherwise from one line of standard input (it is echoed: this is a
//! test tool, not the app).

use std::io::BufRead;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use dgd_vault::crypto::{
    CrashDumpGuard, KdfParams, Keyfile, MasterKey, Passphrase, SecretBytes, generate_passphrase,
    memory_lock_supported,
};
use dgd_vault::{
    ContainerKind, Credentials, DraftId, Expect, Package, Protection, RecoveryStore, VaultLimits,
    open, read_limited, save,
};
use docugrid_ast::{Block, BlockContent, BlockId, Direction, Document, Inline, Lang};

type Res = Result<(), Box<dyn std::error::Error>>;

fn read_passphrase() -> Result<Passphrase, Box<dyn std::error::Error>> {
    let text = match std::env::var("DGD_PASSPHRASE") {
        Ok(p) => p,
        Err(_) => {
            eprint!("Passphrase: ");
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line)?;
            line.trim_end_matches(['\r', '\n']).to_owned()
        }
    };
    Ok(Passphrase::new(&text)?)
}

fn keyfile_arg(arg: Option<&String>) -> Result<Option<Keyfile>, Box<dyn std::error::Error>> {
    match arg {
        None => Ok(None),
        Some(p) => Ok(Some(Keyfile::from_bytes(&std::fs::read(p)?)?)),
    }
}

fn para(
    id: &str,
    lang: Lang,
    dir: Direction,
    text: &str,
) -> Result<Block, Box<dyn std::error::Error>> {
    Ok(Block {
        id: BlockId::new(id)?,
        dir,
        lang: Some(lang),
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines: vec![Inline::text(text)],
        },
    })
}

fn sample() -> Result<Package, Box<dyn std::error::Error>> {
    let mut doc = Document::new("DocuGrid Phase 1 sample")?;
    let blocks = &mut doc.sections[0].blocks;
    blocks.push(para(
        "en",
        Lang::En,
        Direction::Ltr,
        "Liquidity coverage ratio stayed above 100%.",
    )?);
    blocks.push(para(
        "bn",
        Lang::Bn,
        Direction::Ltr,
        "তারল্য কভারেজ অনুপাত ১০০% এর উপরে ছিল।",
    )?);
    blocks.push(para(
        "ar",
        Lang::Ar,
        Direction::Rtl,
        "بقيت نسبة تغطية السيولة فوق 100٪.",
    )?);
    Ok(Package::new(doc))
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "NO" }
}

fn on(applies: bool, b: bool) -> &'static str {
    if applies { yes(b) } else { "n/a on this OS" }
}

fn selfcheck() -> Res {
    let mut ok = true;
    println!(
        "DocuGrid Phase 1 self-check ({} {})",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    let guard = CrashDumpGuard::engage();
    let p = guard.protection();
    println!(
        "crash dumps: heap excluded from WER reports ... {}",
        on(cfg!(windows), p.wer_heap_excluded)
    );
    println!(
        "crash dumps: fault dialogs suppressed ......... {}",
        on(cfg!(windows), p.fault_dialogs_suppressed)
    );
    println!(
        "crash dumps: terminate on crash ............... {}",
        yes(p.terminate_on_crash)
    );
    println!(
        "crash dumps: core dumps disabled (Linux/macOS)  {}",
        on(cfg!(unix), p.core_dumps_disabled)
    );
    if cfg!(windows) {
        ok &= p.wer_heap_excluded && p.fault_dialogs_suppressed && p.terminate_on_crash;
    }

    let locking = memory_lock_supported();
    println!(
        "memory locking available ...................... {}",
        yes(locking)
    );
    ok &= locking;

    let pass = generate_passphrase()?;
    let strength = pass.strength(&[]);
    println!(
        "generated passphrase strength ................. {} bits ({})",
        strength.bits,
        yes(strength.acceptable)
    );
    ok &= strength.acceptable;

    let started = Instant::now();
    let master = MasterKey::create(&pass, None, KdfParams::BLUEPRINT)?;
    println!(
        "Argon2id 256 MiB / t=4 / p=4 ................... {:.1} s",
        started.elapsed().as_secs_f64()
    );
    println!(
        "master key locked in RAM (VirtualLock) ........ {}",
        yes(master.is_memory_locked())
    );
    ok &= master.is_memory_locked();

    let dir = std::env::temp_dir().join(format!("dgd-selfcheck-{}", DraftId::generate()?.as_str()));
    std::fs::create_dir_all(&dir)?;
    let result = (|| -> Result<bool, Box<dyn std::error::Error>> {
        let pkg = sample()?;
        let path = dir.join("sample.dgd");
        save(&path, &pkg, Protection::Encrypted(&master))?;
        let store = RecoveryStore::open(dir.join("recovery"))?;
        let id = DraftId::generate()?;
        store.save(&id, &pkg, Protection::Encrypted(&master))?;
        let mut clean = true;
        for f in [
            path.clone(),
            dir.join("recovery")
                .join(format!("{}.dgdraft", id.as_str())),
        ] {
            let bytes = std::fs::read(&f)?;
            for needle in ["তারল্য", "Liquidity", "السيولة"] {
                if bytes.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    clean = false;
                }
            }
        }
        println!(
            "saved files contain no plaintext .............. {}",
            yes(clean)
        );
        let limits = VaultLimits::default();
        let bytes = read_limited(&path, limits.max_container)?;
        let opened = open(
            &bytes,
            Expect::Document,
            Credentials::Master(&master),
            &limits,
        )?;
        let same = opened.package == pkg && opened.kind == ContainerKind::Encrypted;
        println!(
            "protected save reopens unchanged .............. {}",
            yes(same)
        );
        Ok(clean && same)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    ok &= result?;

    println!();
    println!(
        "{}",
        if ok {
            "PASS"
        } else {
            "FAIL (see NO lines above)"
        }
    );
    if ok {
        Ok(())
    } else {
        Err("self-check failed".into())
    }
}

fn demo(out: &str, keyfile: Option<Keyfile>) -> Res {
    let pass = read_passphrase()?;
    let strength = pass.strength(&[]);
    if !strength.acceptable {
        return Err(format!(
            "passphrase too weak: about {} bits, 80 needed. {}",
            strength.bits,
            strength.feedback.join(" ")
        )
        .into());
    }
    let master = MasterKey::create(&pass, keyfile.as_ref(), KdfParams::BLUEPRINT)?;
    save(Path::new(out), &sample()?, Protection::Encrypted(&master))?;
    println!("saved {out}");
    Ok(())
}

fn open_cmd(path: &str, keyfile: Option<Keyfile>) -> Res {
    let limits = VaultLimits::default();
    let bytes = read_limited(Path::new(path), limits.max_container)?;
    let kind = ContainerKind::detect(&bytes)?;
    let pass;
    let creds = if kind == ContainerKind::Plain {
        Credentials::None
    } else {
        pass = read_passphrase()?;
        Credentials::Passphrase {
            passphrase: &pass,
            keyfile: keyfile.as_ref(),
        }
    };
    let expect = if kind == ContainerKind::EncryptedRecovery {
        Expect::Recovery
    } else {
        Expect::Document
    };
    let opened = open(&bytes, expect, creds, &limits)?;
    let doc = opened.package.document();
    println!("{}: {}", kind.describe(), doc.title);
    println!(
        "sections: {}, blocks: {}",
        doc.sections.len(),
        doc.block_count()
    );
    for name in opened.package.part_names() {
        println!("part: {name}");
    }
    Ok(())
}

fn run(args: &[String]) -> Res {
    match args.first().map(String::as_str) {
        Some("selfcheck") => selfcheck(),
        Some("passphrase") => {
            println!("{}", generate_passphrase()?.expose());
            Ok(())
        }
        Some("new-keyfile") if args.len() == 2 => {
            let kf = Keyfile::generate()?;
            dgd_vault::write_atomic(Path::new(&args[1]), &kf.to_bytes())?;
            println!("wrote {}", args[1]);
            Ok(())
        }
        Some("demo") if args.len() >= 2 => demo(&args[1], keyfile_arg(args.get(2))?),
        Some("open") if args.len() >= 2 => open_cmd(&args[1], keyfile_arg(args.get(2))?),
        Some("crash-test") => {
            // Holds a key in locked memory, then crashes. With the guard
            // engaged the process is terminated at once: no Windows Error
            // Reporting dialog and no heap in any crash report.
            let _guard = CrashDumpGuard::engage();
            let _key = SecretBytes::<32>::random()?;
            eprintln!("simulating a crash with a secret key in memory");
            panic!("simulated crash (expected)");
        }
        Some("check") => {
            let s = read_passphrase()?.strength(&[]);
            println!("about {} bits: {}", s.bits, if s.acceptable { "acceptable" } else { "too weak (80 needed)" });
            for f in s.feedback {
                println!("  {f}");
            }
            Ok(())
        }
        _ => Err("usage: dgd selfcheck | passphrase | new-keyfile OUT | demo OUT [KEYFILE] | open FILE [KEYFILE] | check | crash-test".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
