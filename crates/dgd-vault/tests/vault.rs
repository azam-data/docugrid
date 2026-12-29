//! Phase 1 exit-gate tests for the `.dgd` container: Zip-Slip, zip bombs,
//! malformed and lying archives, manifest checks, encrypted and recovery
//! round trips, atomic saves and "no plaintext on disk".
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Write};
use std::path::Path;

use dgd_vault::crypto::{
    CryptoError, KdfParams, KdfPolicy, Keyfile, MasterKey, OpenLimits, Passphrase, SealedKind,
};
use dgd_vault::{
    ContainerKind, Credentials, DraftId, Expect, PLAIN_MAGIC, Package, Protection, RecoveryStore,
    VaultError, VaultLimits, open, save, write_atomic,
};
use docugrid_ast::{Block, BlockContent, BlockId, Direction, Document, Inline, Lang};
use proptest::prelude::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CANARY: &str = "CANARY-তারল্য-অনুপাত-7f3a";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR-not-really-but-magic-is-enough";

fn limits() -> VaultLimits {
    VaultLimits {
        crypto: OpenLimits {
            kdf: KdfPolicy {
                min: fast(),
                ..KdfPolicy::default()
            },
            ..OpenLimits::default()
        },
        ..VaultLimits::default()
    }
}

fn fast() -> KdfParams {
    KdfParams {
        m_cost_kib: 8 * 1024,
        t_cost: 1,
        p_cost: 1,
    }
}

fn pass() -> Passphrase {
    Passphrase::new("অর্থ-مال-ledger-২০২৬").unwrap()
}

fn master(keyfile: Option<&Keyfile>) -> MasterKey {
    MasterKey::create(&pass(), keyfile, fast()).unwrap()
}

fn package() -> Package {
    let mut doc = Document::new("ALCO pack Q4").unwrap();
    doc.sections[0].blocks.push(Block {
        id: BlockId::new("p1").unwrap(),
        dir: Direction::Auto,
        lang: Some(Lang::Bn),
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Paragraph {
            style: Default::default(),
            align: Default::default(),
            inlines: vec![Inline::text(CANARY)],
        },
    });
    let mut pkg = Package::new(doc);
    let asset = pkg.add_asset("png", PNG.to_vec()).unwrap();
    pkg.document_mut().sections[0].blocks.push(Block {
        id: BlockId::new("img").unwrap(),
        dir: Direction::Auto,
        lang: None,
        span: None,
        sidebar: None,
        format: Default::default(),
        track: Default::default(),
        content: BlockContent::Image {
            asset,
            alt: "logo".into(),
            crop: None,
            rotate: 0,
            border: None,
            width: None,
            place: docugrid_ast::Placement::default(),
            wrap: false,
            caption: vec![],
        },
    });
    pkg.set_part(
        "theme.json",
        format!(r#"{{"name":"{CANARY}"}}"#).into_bytes(),
    )
    .unwrap();
    pkg.set_part("model.xlsx", b"PK\x03\x04 pretend workbook".to_vec())
        .unwrap();
    pkg.set_part("snapshots/q4.parquet", b"PAR1 rows PAR1".to_vec())
        .unwrap();
    pkg.set_part("bibliography.bib", b"@misc{bb, title={BRPD}}".to_vec())
        .unwrap();
    pkg
}

fn manifest(encrypted: bool) -> Vec<u8> {
    format!(
        r#"{{"format":"dgd","format_version":1,"schema_version":1,"app_version":"0.1.0","encrypted":{encrypted},"snapshot_embedded":false}}"#
    )
    .into_bytes()
}

fn document() -> Vec<u8> {
    Document::new("t").unwrap().to_json().unwrap()
}

fn opts(m: CompressionMethod) -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(m)
}

/// A ZIP with a valid manifest and document plus `extra` entries.
fn raw_zip(extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&manifest(false)).unwrap();
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&document()).unwrap();
    for (name, data) in extra {
        z.start_file(*name, opts(CompressionMethod::Deflated))
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn plain(zip: &[u8]) -> Vec<u8> {
    let mut v = PLAIN_MAGIC.to_vec();
    v.extend_from_slice(zip);
    v
}

fn open_plain(bytes: &[u8]) -> Result<dgd_vault::Opened, VaultError> {
    open(bytes, Expect::Document, Credentials::None, &limits())
}

/// Offsets of central-directory records, by entry name.
fn central_record(zip: &[u8], name: &str) -> usize {
    let mut i = 0;
    while let Some(p) = zip[i..].windows(4).position(|w| w == b"PK\x01\x02") {
        let at = i + p;
        let n = u16::from_le_bytes([zip[at + 28], zip[at + 29]]) as usize;
        if &zip[at + 46..at + 46 + n] == name.as_bytes() {
            return at;
        }
        i = at + 4;
    }
    panic!("no central record for {name}");
}

fn local_offset(zip: &[u8], name: &str) -> usize {
    let c = central_record(zip, name);
    u32::from_le_bytes(zip[c + 42..c + 46].try_into().unwrap()) as usize
}

// ---------------------------------------------------------------------------
// Round trips

#[test]
fn plain_round_trip_is_exact_and_deterministic() {
    let pkg = package();
    let bytes = pkg.to_bytes(Protection::None).unwrap();
    assert_eq!(&bytes[..8], &PLAIN_MAGIC);
    assert_eq!(
        bytes,
        pkg.to_bytes(Protection::None).unwrap(),
        "same input, same bytes"
    );
    let opened = open_plain(&bytes).unwrap();
    assert_eq!(opened.kind, ContainerKind::Plain);
    assert_eq!(opened.package, pkg);
    assert!(!opened.manifest.encrypted);
    assert!(opened.manifest.snapshot_embedded);
    assert!(opened.master.is_none());
    // A plain file needs no credentials but ignores them if given.
    let p = pass();
    open(
        &bytes,
        Expect::Document,
        Credentials::Passphrase {
            passphrase: &p,
            keyfile: None,
        },
        &limits(),
    )
    .unwrap();
}

#[test]
fn encrypted_round_trip_with_and_without_keyfile() {
    let pkg = package();
    for keyfile in [None, Some(Keyfile::generate().unwrap())] {
        let m = master(keyfile.as_ref());
        let bytes = pkg.to_bytes(Protection::Encrypted(&m)).unwrap();
        assert_eq!(
            ContainerKind::detect(&bytes).unwrap(),
            ContainerKind::Encrypted
        );
        assert!(!contains(&bytes, CANARY.as_bytes()));
        let p = pass();
        let opened = open(
            &bytes,
            Expect::Document,
            Credentials::Passphrase {
                passphrase: &p,
                keyfile: keyfile.as_ref(),
            },
            &limits(),
        )
        .unwrap();
        assert_eq!(opened.package, pkg);
        assert!(opened.manifest.encrypted);
        // Re-save with the cached master key: no Argon2, new ciphertext.
        let master2 = opened.master.unwrap();
        let again = pkg.to_bytes(Protection::Encrypted(&master2)).unwrap();
        assert_ne!(again, bytes, "every save uses a fresh nonce");
        let reopened = open(&again, Expect::Document, Credentials::Master(&m), &limits()).unwrap();
        assert_eq!(reopened.package, pkg);
    }
}

#[test]
fn wrong_or_missing_credentials_fail_cleanly() {
    let pkg = package();
    let m = master(None);
    let bytes = pkg.to_bytes(Protection::Encrypted(&m)).unwrap();
    let wrong = Passphrase::new("not the passphrase at all").unwrap();
    let err = open(
        &bytes,
        Expect::Document,
        Credentials::Passphrase {
            passphrase: &wrong,
            keyfile: None,
        },
        &limits(),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        VaultError::Crypto(CryptoError::Authentication)
    ));
    assert!(matches!(open_plain(&bytes), Err(VaultError::Crypto(_))));
    let other = master(None);
    assert!(matches!(
        open(
            &bytes,
            Expect::Document,
            Credentials::Master(&other),
            &limits()
        ),
        Err(VaultError::Crypto(CryptoError::Authentication))
    ));
}

#[test]
fn drafts_and_documents_cannot_be_swapped() {
    let pkg = package();
    let m = master(None);
    let draft = pkg.to_recovery_bytes(Protection::Encrypted(&m)).unwrap();
    let doc = pkg.to_bytes(Protection::Encrypted(&m)).unwrap();
    assert_eq!(
        ContainerKind::detect(&draft).unwrap(),
        ContainerKind::EncryptedRecovery
    );
    let c = Credentials::Master(&m);
    assert!(matches!(
        open(&draft, Expect::Document, c, &limits()),
        Err(VaultError::WrongKind { .. })
    ));
    assert!(matches!(
        open(&doc, Expect::Recovery, c, &limits()),
        Err(VaultError::WrongKind { .. })
    ));
    assert_eq!(
        open(&draft, Expect::Recovery, c, &limits())
            .unwrap()
            .package,
        pkg
    );
    // Relabelling the magic doesn't help: the keys differ (K_tmp).
    let mut relabelled = draft.clone();
    relabelled[..8].copy_from_slice(&doc[..8]);
    assert!(open(&relabelled, Expect::Document, c, &limits()).is_err());
}

// ---------------------------------------------------------------------------
// Magic header

#[test]
fn unknown_magic_is_refused_before_parsing() {
    let zip = raw_zip(&[]);
    let mut newer = plain(&zip);
    newer[5] = 2;
    for bytes in [
        Vec::new(),
        b"DGRD".to_vec(),
        zip.clone(), // a bare ZIP / renamed .docx
        b"%PDF-1.7\n".to_vec(),
        newer,                                // future format version
        b"dgrd\0\x01\0\0PK\x03\x04".to_vec(), // wrong case
    ] {
        assert!(matches!(open_plain(&bytes), Err(VaultError::BadMagic)));
    }
    open_plain(&plain(&zip)).unwrap();
}

#[test]
fn oversized_files_are_refused_before_parsing() {
    let bytes = plain(&raw_zip(&[]));
    let l = VaultLimits {
        max_container: bytes.len() - 1,
        ..limits()
    };
    assert!(matches!(
        open(&bytes, Expect::Document, Credentials::None, &l),
        Err(VaultError::Limit(_))
    ));
}

// ---------------------------------------------------------------------------
// Zip-Slip and entry types

#[test]
fn zip_slip_and_unknown_names_are_refused() {
    let names = [
        "../evil.dll",
        "..\\..\\Windows\\System32\\evil.dll",
        "/etc/cron.d/evil",
        "C:\\Users\\Public\\evil.exe",
        "C:/Users/Public/evil.exe",
        "\\\\server\\share\\evil",
        "assets/../../evil",
        "assets/../manifest.json",
        "./theme.json",
        "theme.json/",
        "theme.json ",
        "theme.json.",
        "theme.json::$DATA",
        "THEME.JSON",
        "CON",
        "aux.json",
        "evil.exe",
        "macros/vbaProject.bin",
        "théme.json",
    ];
    for name in names {
        let bytes = plain(&raw_zip(&[(name, b"{}")]));
        match open_plain(&bytes) {
            Err(VaultError::UnsafeEntry { .. }) => {}
            other => panic!("{name:?} gave {other:?}"),
        }
    }
}

#[test]
fn nul_in_names_is_refused() {
    let zip = raw_zip(&[("theme.jsonX", b"{}")]);
    let patched: Vec<u8> = replace_all(&zip, b"theme.jsonX", b"theme.json\0");
    assert!(matches!(
        open_plain(&plain(&patched)),
        Err(VaultError::UnsafeEntry { .. })
    ));
}

#[test]
fn symlinks_and_directories_are_refused() {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&manifest(false)).unwrap();
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&document()).unwrap();
    z.add_symlink(
        "theme.json",
        "C:\\Windows\\win.ini",
        SimpleFileOptions::default(),
    )
    .unwrap();
    let bytes = plain(&z.finish().unwrap().into_inner());
    assert!(
        matches!(open_plain(&bytes), Err(VaultError::UnsafeEntry { reason, .. }) if reason.contains("symbolic"))
    );

    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&manifest(false)).unwrap();
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&document()).unwrap();
    z.add_directory("assets/", SimpleFileOptions::default())
        .unwrap();
    let bytes = plain(&z.finish().unwrap().into_inner());
    assert!(matches!(
        open_plain(&bytes),
        Err(VaultError::UnsafeEntry { .. })
    ));
}

#[test]
fn duplicate_entries_are_refused() {
    let zip = raw_zip(&[("theme.json", br#"{"a":1}"#), ("themX.json", br#"{"b":2}"#)]);
    let patched = replace_all(&zip, b"themX.json", b"theme.json");
    assert!(open_plain(&plain(&patched)).is_err());
    let zip = raw_zip(&[("document.jsoX", &document())]);
    let patched = replace_all(&zip, b"document.jsoX", b"document.json");
    assert!(open_plain(&plain(&patched)).is_err());
}

#[test]
fn unsupported_compression_methods_are_refused() {
    let zip = raw_zip(&[("theme.json", br#"{"a":1}"#)]);
    let mut patched = zip.clone();
    let c = central_record(&zip, "theme.json");
    let l = local_offset(&zip, "theme.json");
    for at in [c + 10, l + 8] {
        patched[at..at + 2].copy_from_slice(&12u16.to_le_bytes()); // bzip2
    }
    assert!(open_plain(&plain(&patched)).is_err());
}

// ---------------------------------------------------------------------------
// Zip bombs and lying headers

#[test]
fn high_ratio_entries_are_refused_before_decompression() {
    let mut bomb = b"{\"a\":\"".to_vec();
    bomb.resize(20 * 1024 * 1024, b' ');
    bomb.extend_from_slice(b"\"}");
    let bytes = plain(&raw_zip(&[("theme.json", &bomb)]));
    assert!(bytes.len() < 200 * 1024, "the bomb is small on disk");
    match open_plain(&bytes) {
        Err(VaultError::Limit(reason)) => assert!(reason.contains("ratio")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn size_and_count_limits_apply() {
    let big = vec![b'7'; 300 * 1024];
    let mut json = b"[".to_vec();
    json.extend_from_slice(&big);
    json.push(b']');
    let bytes = plain(&raw_zip(&[("theme.json", &json)]));
    let tight = VaultLimits {
        max_entry: 256 * 1024,
        max_ratio: u64::MAX,
        ..limits()
    };
    assert!(matches!(
        open(&bytes, Expect::Document, Credentials::None, &tight),
        Err(VaultError::Limit(_))
    ));
    let tight = VaultLimits {
        max_total: 256 * 1024,
        max_ratio: u64::MAX,
        ..limits()
    };
    assert!(matches!(
        open(&bytes, Expect::Document, Credentials::None, &tight),
        Err(VaultError::Limit(_))
    ));
    let tight = VaultLimits {
        max_entries: 2,
        ..limits()
    };
    assert!(matches!(
        open(&bytes, Expect::Document, Credentials::None, &tight),
        Err(VaultError::Limit(_))
    ));
}

#[test]
fn lying_sizes_are_caught() {
    let body = format!(r#"{{"k":"{}"}}"#, "v".repeat(5000));
    let zip = raw_zip(&[("theme.json", body.as_bytes())]);
    let c = central_record(&zip, "theme.json");
    let l = local_offset(&zip, "theme.json");
    for claimed in [10u32, 4000, 6000, 1_000_000] {
        let mut patched = zip.clone();
        patched[c + 24..c + 28].copy_from_slice(&claimed.to_le_bytes());
        patched[l + 22..l + 26].copy_from_slice(&claimed.to_le_bytes());
        assert!(open_plain(&plain(&patched)).is_err(), "claimed {claimed}");
    }
    // A flipped data byte fails the CRC.
    let mut patched = zip.clone();
    let data_at = l + 30 + "theme.json".len() + 5;
    patched[data_at] ^= 0x40;
    assert!(open_plain(&plain(&patched)).is_err());
}

#[test]
fn overlapping_entries_are_refused() {
    let zip = raw_zip(&[
        ("theme.json", br#"{"a":1}"#),
        ("data_queries.json", br#"{"a":1}"#),
    ]);
    let target = (local_offset(&zip, "theme.json") as u32).to_le_bytes();
    let c = central_record(&zip, "data_queries.json");
    let mut patched = zip.clone();
    patched[c + 42..c + 46].copy_from_slice(&target);
    assert!(open_plain(&plain(&patched)).is_err());
}

#[test]
fn prepended_appended_and_commented_archives_are_refused() {
    let zip = raw_zip(&[]);
    let mut prepended = b"MZ\x90\0garbage".to_vec();
    prepended.extend_from_slice(&zip);
    let mut appended = zip.clone();
    appended.extend_from_slice(b"trailing");
    let mut commented = zip.clone();
    let n = commented.len();
    commented[n - 2..].copy_from_slice(&4u16.to_le_bytes());
    commented.extend_from_slice(b"note");
    for bad in [prepended, appended, commented] {
        assert!(matches!(
            open_plain(&plain(&bad)),
            Err(VaultError::Malformed(_))
        ));
    }
}

#[test]
fn zip64_markers_are_refused() {
    let zip = raw_zip(&[]);
    let mut patched = zip.clone();
    let n = patched.len();
    patched[n - 12..n - 8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        open_plain(&plain(&patched)),
        Err(VaultError::Malformed(_))
    ));
}

// ---------------------------------------------------------------------------
// Manifest and parts

fn zip_with(manifest_bytes: &[u8], doc: &[u8], extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(manifest_bytes).unwrap();
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(doc).unwrap();
    for (name, data) in extra {
        z.start_file(*name, opts(CompressionMethod::Stored))
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn required_parts_and_manifest_rules() {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&document()).unwrap();
    let no_manifest = plain(&z.finish().unwrap().into_inner());
    assert!(matches!(
        open_plain(&no_manifest),
        Err(VaultError::Missing("manifest.json"))
    ));

    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&manifest(false)).unwrap();
    let no_doc = plain(&z.finish().unwrap().into_inner());
    assert!(matches!(
        open_plain(&no_doc),
        Err(VaultError::Missing("document.json"))
    ));

    let m = String::from_utf8(manifest(false)).unwrap();
    for bad in [
        m.replace(r#""dgd""#, r#""docx""#),
        m.replace(r#""format_version":1"#, r#""format_version":2"#),
        m.replace(r#""schema_version":1"#, r#""schema_version":9"#),
        m.replace("0.1.0", "0.1.0; rm -rf /"),
        m.replace(r#""encrypted":false"#, r#""encrypted":true"#),
        m.replace(
            r#""snapshot_embedded":false"#,
            r#""snapshot_embedded":true"#,
        ),
        m.replace('}', r#","autorun":"calc.exe"}"#),
        "not json".to_owned(),
    ] {
        let bytes = plain(&zip_with(bad.as_bytes(), &document(), &[]));
        assert!(open_plain(&bytes).is_err(), "{bad}");
    }
    // Snapshots present but not declared.
    let bytes = plain(&zip_with(
        &manifest(false),
        &document(),
        &[("snapshots/a.parquet", b"PAR1xxPAR1")],
    ));
    assert!(matches!(open_plain(&bytes), Err(VaultError::Manifest(_))));
}

#[test]
fn encrypted_flag_must_match_the_container() {
    // An encrypted container whose manifest says "plain".
    let m = master(None);
    let zip = zip_with(&manifest(false), &document(), &[]);
    let sealed = dgd_vault::crypto::seal(SealedKind::Document, &m, &zip).unwrap();
    assert!(matches!(
        open(
            &sealed,
            Expect::Document,
            Credentials::Master(&m),
            &limits()
        ),
        Err(VaultError::Manifest(_))
    ));
}

#[test]
fn hostile_zip_inside_an_encrypted_container_is_still_refused() {
    let m = master(None);
    // A well-formed package with a traversal entry added, then sealed.
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("manifest.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&manifest(true)).unwrap();
    z.start_file("document.json", opts(CompressionMethod::Deflated))
        .unwrap();
    z.write_all(&document()).unwrap();
    z.start_file("../../evil.dll", opts(CompressionMethod::Stored))
        .unwrap();
    z.write_all(b"MZ").unwrap();
    let zip = z.finish().unwrap().into_inner();
    let sealed = dgd_vault::crypto::seal(SealedKind::Document, &m, &zip).unwrap();
    assert!(matches!(
        open(
            &sealed,
            Expect::Document,
            Credentials::Master(&m),
            &limits()
        ),
        Err(VaultError::UnsafeEntry { .. })
    ));
}

#[test]
fn part_contents_are_checked() {
    let hash_of_other = blake3::hash(b"something else").to_hex();
    let png_name = format!("assets/{hash_of_other}.png");
    let jpg_hash = blake3::hash(PNG).to_hex();
    let jpg_name = format!("assets/{jpg_hash}.jpg");
    let cases: Vec<(&str, &[u8])> = vec![
        (png_name.as_str(), PNG), // hash mismatch
        (jpg_name.as_str(), PNG), // PNG bytes named .jpg
        ("model.xlsx", b"MZ not a workbook"),
        ("snapshots/a.parquet", b"not parquet"),
        ("theme.json", b"{not json"),
        ("bibliography.bib", b"\xff\xfe bad utf8"),
    ];
    for (name, data) in cases {
        let mut pkg = Package::new(Document::new("t").unwrap());
        assert!(
            pkg.set_part(name, data.to_vec()).is_err(),
            "set_part {name}"
        );
        let declared = name.starts_with("snapshots/");
        let m = String::from_utf8(manifest(false)).unwrap();
        let m = if declared {
            m.replace(
                r#""snapshot_embedded":false"#,
                r#""snapshot_embedded":true"#,
            )
        } else {
            m
        };
        let bytes = plain(&zip_with(m.as_bytes(), &document(), &[(name, data)]));
        assert!(
            matches!(open_plain(&bytes), Err(VaultError::BadPart { .. })),
            "open {name}"
        );
    }
    // The package writes manifest.json and document.json itself.
    let mut pkg = Package::new(Document::new("t").unwrap());
    assert!(pkg.set_part("manifest.json", manifest(false)).is_err());
    assert!(pkg.set_part("document.json", document()).is_err());
    assert!(pkg.set_part("../x", vec![]).is_err());
}

#[test]
fn referenced_images_must_be_present() {
    let mut pkg = package();
    let name = pkg
        .part_names()
        .find(|n| n.starts_with("assets/"))
        .unwrap()
        .to_owned();
    assert!(pkg.remove_part(&name));
    assert_eq!(pkg.missing_assets().len(), 1);
    assert!(matches!(
        pkg.to_bytes(Protection::None),
        Err(VaultError::BadPart { .. })
    ));
}

#[test]
fn invalid_documents_are_refused() {
    let mut v: serde_json::Value = serde_json::from_slice(&document()).unwrap();
    v["title"] = serde_json::json!("a\u{0}b");
    let doc = serde_json::to_vec(&v).unwrap();
    let bytes = plain(&zip_with(&manifest(false), &doc, &[]));
    assert!(matches!(open_plain(&bytes), Err(VaultError::Ast(_))));
}

/// A file with several documents (Phase MD).
#[test]
fn several_documents_round_trip() {
    let single = package().to_bytes(Protection::None).unwrap();
    let opened = open_plain(&single).unwrap();
    assert_eq!(opened.manifest.format_version, 1);
    assert!(opened.package.list().is_single());

    let mut pkg = package();
    let monthly = Document::new("Monthly").unwrap();
    let id = pkg
        .add_document(monthly, Some("October".into()), Some("Monthly report"))
        .unwrap();
    assert_eq!(pkg.document().title, "ALCO pack Q4", "still the open one");
    assert!(pkg.switch_to(&id));
    assert_eq!(pkg.document().title, "Monthly");
    let m = master(None);
    for protection in [Protection::None, Protection::Encrypted(&m)] {
        let bytes = pkg.to_bytes(protection).unwrap();
        let back = open(&bytes, Expect::Document, Credentials::Master(&m), &limits()).unwrap();
        assert_eq!(back.manifest.format_version, 2);
        assert_eq!(back.package, pkg);
    }

    // The picture of a document that isn't open must be there too.
    let picture = pkg.part_names().find(|n| n.starts_with("assets/"));
    let picture = picture.unwrap().to_owned();
    pkg.remove_part(&picture);
    assert!(matches!(
        pkg.to_bytes(Protection::None),
        Err(VaultError::BadPart { .. })
    ));
}

/// A version is one document, whichever is open.
#[test]
fn a_version_is_of_one_document() {
    let mut pkg = package();
    let first = pkg.open_id().clone();
    let id = pkg
        .add_document(Document::new("Monthly").unwrap(), None, None)
        .unwrap();
    for (n, id) in [&first, &id].into_iter().enumerate() {
        let version = pkg.to_version(id).unwrap();
        pkg.set_part(&format!("versions/{n}.zip"), version).unwrap();
    }
    let shared: Vec<String> = pkg.part_names().map(str::to_owned).collect();
    let version = |name: &str| pkg.from_version(name, &shared, &limits()).unwrap();
    assert_eq!(version("versions/0.zip").document(), pkg.document());
    assert_eq!(version("versions/1.zip").document().title, "Monthly");
    assert!(version("versions/1.zip").list().is_single());
}

#[test]
fn a_file_of_a_later_layout_says_so() {
    let m = String::from_utf8(manifest(false)).unwrap();
    let m = m.replace(r#""format_version":1"#, r#""format_version":3"#);
    let part: (&str, &[u8]) = ("something_new.json", b"{}");
    for extra in [&[][..], &[part]] {
        let bytes = plain(&zip_with(m.as_bytes(), &document(), extra));
        assert!(matches!(open_plain(&bytes), Err(VaultError::Newer)));
    }
}

// ---------------------------------------------------------------------------
// Disk: atomic saves, recovery drafts, no plaintext spills

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn replace_all(hay: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut out = hay.to_vec();
    let mut i = 0;
    while i + from.len() <= out.len() {
        if &out[i..i + from.len()] == from {
            out[i..i + from.len()].copy_from_slice(to);
            i += from.len();
        } else {
            i += 1;
        }
    }
    out
}

fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(files_under(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn canary_forms() -> Vec<Vec<u8>> {
    let utf16: Vec<u8> = CANARY.encode_utf16().flat_map(u16::to_le_bytes).collect();
    vec![
        CANARY.as_bytes().to_vec(),
        utf16,
        "তারল্য".as_bytes().to_vec(),
        "CANARY".as_bytes().to_vec(),
    ]
}

#[test]
fn protected_documents_never_touch_disk_in_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Q4 ALCO pack.dgd");
    let pkg = package();
    let m = master(None);
    save(&path, &pkg, Protection::Encrypted(&m)).unwrap();
    save(&path, &pkg, Protection::Encrypted(&m)).unwrap(); // overwrite
    let store = RecoveryStore::open(dir.path().join("recovery")).unwrap();
    let id = DraftId::generate().unwrap();
    store.save(&id, &pkg, Protection::Encrypted(&m)).unwrap();
    store.save(&id, &pkg, Protection::Encrypted(&m)).unwrap();

    let files = files_under(dir.path());
    assert_eq!(files.len(), 2, "only the document and one draft: {files:?}");
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        for form in canary_forms() {
            assert!(
                !contains(&bytes, &form),
                "plaintext found in {}",
                f.display()
            );
        }
        assert!(!f.to_string_lossy().ends_with(".tmp"));
    }

    // And both come back.
    let bytes = std::fs::read(&path).unwrap();
    let p = pass();
    let opened = open(
        &bytes,
        Expect::Document,
        Credentials::Passphrase {
            passphrase: &p,
            keyfile: None,
        },
        &limits(),
    )
    .unwrap();
    assert_eq!(opened.package, pkg);
    let drafts = store.list().unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].kind, ContainerKind::EncryptedRecovery);
    let draft = store.load(&id, limits().max_container).unwrap();
    let recovered = open(
        &draft,
        Expect::Recovery,
        Credentials::Passphrase {
            passphrase: &p,
            keyfile: None,
        },
        &limits(),
    )
    .unwrap();
    assert_eq!(recovered.package, pkg);
    store.discard(&id).unwrap();
    store.discard(&id).unwrap();
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn recovery_store_ignores_foreign_files() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecoveryStore::open(dir.path()).unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"hello").unwrap();
    std::fs::write(
        dir.path().join(format!("{}.dgdraft", "0".repeat(32))),
        b"MZ junk!",
    )
    .unwrap();
    std::fs::write(dir.path().join("../escape.dgdraft"), b"x").ok();
    let id = DraftId::generate().unwrap();
    store.save(&id, &package(), Protection::None).unwrap();
    let list = store.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, id);
    assert_eq!(list[0].kind, ContainerKind::Plain);
    assert!(DraftId::parse("../../x").is_none());
    assert!(DraftId::parse(&"A".repeat(32)).is_none());
}

#[test]
fn failed_saves_leave_the_old_file_and_no_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.dgd");
    write_atomic(&path, b"old").unwrap();
    // Target is a directory: rename fails, temp is cleaned up.
    let blocked = dir.path().join("blocked.dgd");
    std::fs::create_dir(&blocked).unwrap();
    std::fs::write(blocked.join("keep"), b"x").unwrap();
    assert!(write_atomic(&blocked, b"new").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

// ---------------------------------------------------------------------------
// Fuzz: arbitrary corruption never panics and never passes silently wrong.

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn corrupted_packages_never_panic(
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..8),
        cut in any::<prop::sample::Index>(),
        truncate in any::<bool>(),
    ) {
        let pkg = package();
        let good = pkg.to_bytes(Protection::None).unwrap();
        let mut bytes = good.clone();
        for (i, v) in &flips {
            let at = 8 + i.index(bytes.len() - 8);
            bytes[at] ^= v | 1;
        }
        if truncate {
            bytes.truncate(8 + cut.index(bytes.len() - 8));
        }
        if let Ok(opened) = open_plain(&bytes) {
            // If a flip landed somewhere harmless (say a timestamp), the
            // content must still be exactly right.
            prop_assert_eq!(opened.package, pkg);
        }
    }

    #[test]
    fn random_bytes_after_the_magic_never_panic(body in prop::collection::vec(any::<u8>(), 0..4096)) {
        let mut bytes = PLAIN_MAGIC.to_vec();
        bytes.extend_from_slice(&body);
        let _ = open_plain(&bytes);
    }
}

#[test]
fn single_byte_changes_never_alter_content_silently() {
    // Found by the fuzz test below: a flip in a central-directory name used
    // to rename a part while the local header kept the old name.
    let pkg = package();
    let good = pkg.to_bytes(Protection::None).unwrap();
    for mask in [0x01u8, 0x41, 0xFF] {
        for at in 8..good.len() {
            let mut b = good.clone();
            b[at] ^= mask;
            if let Ok(o) = open_plain(&b) {
                assert!(
                    o.package == pkg,
                    "byte {at} ^ {mask:#x} changed content silently"
                );
            }
        }
    }
}
