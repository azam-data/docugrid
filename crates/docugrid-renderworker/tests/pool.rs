//! The render worker gives the same results as layout in the app, and a
//! render that runs too long is force-stopped.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use docugrid_renderworker::client::{PoolOptions, RenderPool};
use docugrid_typeset::{
    Conformance, Job, JobOutput, LayerOptions, LocalRunner, PdfDate, Prepared, RenderOptions,
    Runner, TypesetError,
};

const LIMIT: Duration = Duration::from_secs(60);

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_docugrid-renderworker"))
}

fn pool() -> RenderPool {
    RenderPool::new(PoolOptions::new(exe())).unwrap()
}

fn doc(markup: &str) -> Prepared {
    Prepared {
        markup: markup.into(),
        files: BTreeMap::new(),
        fonts: Vec::new(),
        figures: Vec::new(),
        chunks: None,
    }
}

fn pdf_job() -> Job {
    Job::Pdf {
        pdf: RenderOptions {
            conformance: Conformance::default(),
            created: PdfDate {
                year: 2026,
                month: 12,
                day: 17,
                hour: 9,
                minute: 0,
                second: 0,
            },
        },
        layers: LayerOptions::default(),
    }
}

const SAMPLE: &str = "#set document(title: \"Report\")\n#set text(lang: \"en\")\n= Quarterly report\n\nRevenue rose.\n\n#pagebreak()\n\n== Notes\n\nআমাদের প্রতিবেদন।";

#[test]
fn same_results_as_in_the_app() {
    let pool = pool();
    for job in [
        Job::Preview { max_pages: 10 },
        Job::PageMap,
        Job::UsedFonts,
        pdf_job(),
    ] {
        let here = LocalRunner.run(doc(SAMPLE), &job, LIMIT).unwrap();
        let there = pool.run(doc(SAMPLE), &job, LIMIT).unwrap();
        assert_eq!(here, there, "{job:?}");
    }
}

/// Phase MD: a group goes through the worker document by document, and the
/// worker that joined it goes with the PDFs it was sent.
#[test]
fn a_group_is_the_same_as_in_the_app() {
    use docugrid_typeset::{Group, Input, Member, NoData, Theme, render_group_with};
    let pool = pool();
    let mut document = docugrid_ast::Document::new("October").unwrap();
    document.details.author = "Rahim".into();
    let theme = Theme::default();
    let input = Input {
        document: &document,
        theme: &theme,
        data: &NoData,
        charts: &Default::default(),
        assets: &docugrid_media::AssetStore::new(),
        preset: docugrid_typeset::ExportPreset::Digital,
        fonts: docugrid_typeset::pcfonts::DocFonts::none(),
    };
    let member = Member {
        title: "October",
        input,
    };
    let group = Group {
        title: "Pack",
        front: Some(input),
        members: &[member, member],
        run_on: true,
    };
    let Job::Pdf { pdf, layers } = pdf_job() else {
        unreachable!()
    };
    let options = docugrid_typeset::DocumentOptions {
        pdf,
        timeout: LIMIT,
        layers,
    };
    let here = render_group_with(&LocalRunner, &group, &options).unwrap();
    let there = render_group_with(&pool, &group, &options).unwrap();
    assert_eq!(here.pages, 3);
    assert_eq!(here, there);
    // The next job gets a worker as before.
    pool.run(doc(SAMPLE), &Job::PageMap, LIMIT).unwrap();
}

#[test]
fn extra_fonts_and_files_are_sent_once() {
    let pool = pool();
    let font = docugrid_typeset::fonts::bundled_fonts().remove(0);
    let mut d = doc("#image(\"charts/c0.svg\", width: 1cm)\n\nHello");
    d.fonts.push(font);
    d.files.insert(
        "charts/c0.svg".into(),
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="4"/></svg>"#.to_vec(),
    );
    for _ in 0..3 {
        let out = pool.run(d.clone(), &Job::UsedFonts, LIMIT).unwrap();
        let JobOutput::UsedFonts(list) = out else {
            panic!("wrong output")
        };
        assert!(!list.is_empty());
    }
}

#[test]
fn layout_errors_come_back_as_errors() {
    let pool = pool();
    let err = pool
        .run(doc("#let x = (1 +"), &Job::Preview { max_pages: 1 }, LIMIT)
        .unwrap_err();
    assert!(matches!(err, TypesetError::Compile(_)), "{err:?}");
    // The worker is still fine.
    pool.run(doc("ok"), &Job::PageMap, LIMIT).unwrap();
}

#[test]
fn a_stuck_render_is_stopped_and_the_next_one_works() {
    let pool = pool();
    let stuck = "#for i in range(100000) { for j in range(100000) { } }";
    let started = Instant::now();
    let err = pool
        .run(
            doc(stuck),
            &Job::Preview { max_pages: 1 },
            Duration::from_secs(2),
        )
        .unwrap_err();
    assert!(matches!(err, TypesetError::Timeout(_)), "{err:?}");
    assert!(started.elapsed() < Duration::from_secs(15));
    let out = pool.run(doc(SAMPLE), &Job::PageMap, LIMIT).unwrap();
    assert!(matches!(out, JobOutput::PageMap(_)));
}

#[test]
fn many_jobs_at_once_share_two_workers() {
    let pool = std::sync::Arc::new(pool());
    let threads: Vec<_> = (0..5)
        .map(|i| {
            let pool = std::sync::Arc::clone(&pool);
            std::thread::spawn(move || {
                pool.run(
                    doc(&format!("Page {i}")),
                    &Job::Preview { max_pages: 1 },
                    LIMIT,
                )
                .unwrap()
            })
        })
        .collect();
    for t in threads {
        assert!(matches!(
            t.join().unwrap(),
            JobOutput::Preview { page_count: 1, .. }
        ));
    }
}

#[test]
fn the_worker_refuses_to_run_by_hand() {
    let status = Command::new(exe()).status().unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn a_bad_request_ends_the_worker() {
    let mut child = Command::new(exe())
        .arg("--worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let body = br#"{"body":"Format C:","blobs":[]}"#;
    stdin.write_all(&(body.len() as u32).to_le_bytes()).unwrap();
    stdin.write_all(body).unwrap();
    drop(stdin);
    assert_eq!(
        child.wait().unwrap().code(),
        Some(i32::from(
            docugrid_renderworker::protocol::PROTOCOL_VIOLATION
        ))
    );
}

/// Windows: the worker runs in its own AppContainer, inside a Job Object.
#[cfg(windows)]
#[test]
fn the_worker_is_locked_down() {
    use dgd_sandbox::Isolation;
    let pool = pool();
    let status = pool.warm_up().unwrap();
    assert_eq!(status.isolation, Isolation::AppContainer, "{status:?}");
    assert_eq!(status.report.app_container, Some(true));
    assert_eq!(status.report.in_job, Some(true));
    assert_eq!(status.report.child_process_blocked, Some(true));
    // `None`: the worker cannot even find Documents, which is blocked too.
    assert_ne!(status.report.documents_write_blocked, Some(false));
}

/// Windows: a document that needs more memory than the cap stops the
/// worker, with a message that says so.
#[cfg(windows)]
#[test]
fn the_memory_cap_holds() {
    let mut opts = PoolOptions::new(exe());
    opts.limits.memory_bytes = 256 * 1024 * 1024;
    let pool = RenderPool::new(opts).unwrap();
    let err = pool
        .run(
            doc("#let a = range(100000000)\n#a.len()"),
            &Job::Preview { max_pages: 1 },
            LIMIT,
        )
        .unwrap_err();
    assert!(err.to_string().contains("more memory"), "{err}");
    pool.run(doc("ok"), &Job::PageMap, LIMIT).unwrap();
}

/// Windows: on a Windows 10 build that refuses newer Job Object and
/// process settings, the worker still starts and the shield lists what
/// was left out.
#[cfg(windows)]
#[test]
fn older_windows_10_falls_back() {
    let mut opts = PoolOptions::new(exe());
    opts.limits.pretend_old_windows = true;
    opts.limits.cpu_percent = 50;
    let pool = RenderPool::new(opts).unwrap();
    let status = pool.warm_up().unwrap();
    for s in [
        dgd_sandbox::RELAXED_CPU,
        dgd_sandbox::RELAXED_IME,
        dgd_sandbox::RELAXED_MITIGATIONS,
    ] {
        assert!(status.relaxed.contains(&s), "{status:?}");
    }
    assert_eq!(status.report.in_job, Some(true));
    pool.run(doc(SAMPLE), &Job::PageMap, LIMIT).unwrap();
}

#[test]
fn the_page_editor_keeps_its_layout_in_a_worker() {
    use docugrid_typeset::{LiveCall, LiveReply, LiveRunner, TextMap};
    let pool = pool();
    let ask = |call| pool.live(None, call, LIMIT);
    assert!(
        ask(LiveCall::Svgs(vec![0])).is_err(),
        "nothing laid out yet"
    );
    let update = |markup: &str| {
        pool.live(
            Some(doc(markup)),
            LiveCall::Update {
                document: docugrid_typeset::LiveDocument::default(),
                text: TextMap::default(),
            },
            LIMIT,
        )
        .unwrap()
    };
    let LiveReply::Laid { pages, changed, .. } = update(SAMPLE) else {
        panic!("not a layout");
    };
    assert_eq!((pages, changed), (2, vec![0, 1]));
    // The same worker answers next time, so only the edited page changed.
    let edited = SAMPLE.replace("Revenue rose.", "Revenue rose again.");
    let LiveReply::Laid { changed, .. } = update(&edited) else {
        panic!("not a layout");
    };
    assert_eq!(changed, vec![0]);
    let LiveReply::Svgs(svgs) = ask(LiveCall::Svgs(vec![1])).unwrap() else {
        panic!("not pages");
    };
    assert!(svgs[0].starts_with("<svg"));
    // The editor holds one worker; previews still run on the other.
    let out = pool.run(doc(SAMPLE), &Job::Preview { max_pages: 1 }, LIMIT);
    assert!(matches!(out, Ok(JobOutput::Preview { .. })));
    pool.end_live();
    assert!(ask(LiveCall::Svgs(vec![0])).is_err(), "given back on close");
}

#[test]
fn grammar_is_checked_beside_the_layouts() {
    let pool = pool();
    let options = docugrid_grammar::Options::default();
    assert_eq!(pool.grammar_peak_memory_bytes(), None);
    let texts = ["The the rate rose.", "", "হার বেড়েছে।", "The rate rose."];
    let found = pool.check_grammar(&texts, &options, LIMIT).unwrap();
    let counts: Vec<usize> = found.iter().map(Vec::len).collect();
    assert_eq!(counts, [1, 0, 0, 0], "{found:?}");
    assert_eq!(found[0][0].fixes, ["The"]);
    // One that takes too long is stopped; the next one starts another.
    let late = pool.check_grammar(&["An rate rose again."], &options, Duration::ZERO);
    assert!(late.is_err(), "{late:?}");
    let again = pool.check_grammar(&texts, &options, LIMIT).unwrap();
    assert_eq!(again, found);
}
