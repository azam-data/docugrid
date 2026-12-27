//! The worker side: what `docugrid-renderworker` does with each request.

use std::collections::{BTreeMap, HashMap};

use docugrid_typeset::{
    Cancel, Job, JobOutput, LiveCall, LiveHost, LiveReply, Prepared, TypesetError,
};
use typst::foundations::Bytes;
use typst::text::Font;

use crate::protocol::{
    ErrorKind, FontRef, Hash, MAX_CACHE_BYTES, Request, Response, SandboxReport, hash,
};

/// The worker's state: the fonts and files it was sent, the live layout of
/// the page editor, if it is one, and the grammar rules, once asked for.
#[derive(Debug, Default)]
pub struct Worker {
    cache: HashMap<Hash, Bytes>,
    cache_bytes: u64,
    live: LiveHost,
    grammar: docugrid_grammar::Checker,
}

/// An answer and its blobs.
pub type Answer = (Response, Vec<Vec<u8>>);

impl Worker {
    /// Handles one request.
    pub fn handle(&mut self, req: Request, blobs: Vec<Vec<u8>>) -> Answer {
        match req {
            Request::Hello => (
                Response::Hello {
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    sandbox: SandboxReport {
                        integrity_level: dgd_sandbox::integrity_level(),
                        in_job: dgd_sandbox::in_job(),
                        app_container: dgd_sandbox::app_container(),
                        child_process_blocked: dgd_sandbox::child_process_blocked(),
                        documents_write_blocked: dgd_sandbox::documents_write_blocked(),
                    },
                },
                Vec::new(),
            ),
            Request::Shutdown => (Response::Bye, Vec::new()),
            Request::CheckWorkbook => match blobs.first() {
                Some(xlsx) => match docugrid_calc::CalcWorkbook::from_xlsx(xlsx) {
                    Ok(_) => (Response::WorkbookOk, Vec::new()),
                    Err(e) => (
                        Response::Error {
                            kind: ErrorKind::Request,
                            messages: vec![e.to_string()],
                        },
                        Vec::new(),
                    ),
                },
                None => (
                    Response::Error {
                        kind: ErrorKind::Request,
                        messages: vec!["no spreadsheet".into()],
                    },
                    Vec::new(),
                ),
            },
            Request::CheckGrammar { options } => {
                let texts: Result<Vec<&str>, _> =
                    blobs.iter().map(|b| std::str::from_utf8(b)).collect();
                match texts {
                    Ok(texts) => {
                        let found = self.grammar.check_all(&texts, &options);
                        (Response::Grammar(found), Vec::new())
                    }
                    Err(_) => request_error("a text is not UTF-8".into()),
                }
            }
            Request::Live {
                call,
                new_data,
                files,
                fonts,
                figures,
            } => {
                let document = if matches!(call, LiveCall::Update { .. }) {
                    // The files and fonts are named by their hashes.
                    let world = hash(
                        serde_json::to_string(&(&files, &fonts))
                            .unwrap_or_default()
                            .as_bytes(),
                    );
                    match self.prepare(blobs, new_data, files, fonts, figures, None) {
                        Ok(p) => Some((p, world)),
                        Err(message) => return request_error(message),
                    }
                } else {
                    None
                };
                let out = self.live.handle(document, call);
                // The live layout keeps what its last few layouts used
                // (it ages Typst's cache after each layout, not here: a
                // click or a page drawn must not age it, and going over
                // the whole cache took milliseconds a call on long
                // reports, Phase 8 part 5). Drop the whole cache when the
                // worker nears its memory cap (part 4).
                // The layouts of documents that aren't on show go with it.
                if docugrid_typeset::trim_cache(
                    dgd_sandbox::own_memory_bytes(),
                    crate::client::LIVE_MEMORY_BYTES,
                ) {
                    self.live.drop_others();
                }
                match out {
                    Ok(LiveReply::Svgs(pages)) => (
                        Response::Live(LiveReply::Svgs(Vec::new())),
                        pages.into_iter().map(String::into_bytes).collect(),
                    ),
                    Ok(reply) => (Response::Live(reply), Vec::new()),
                    Err(e) => (
                        Response::Error {
                            kind: ErrorKind::Compile,
                            messages: match e {
                                TypesetError::Compile(m) => m,
                                other => vec![other.to_string()],
                            },
                        },
                        Vec::new(),
                    ),
                }
            }
            Request::Run {
                job,
                new_data,
                files,
                fonts,
                figures,
                chunks,
            } => match self.prepare(blobs, new_data, files, fonts, figures, chunks) {
                Ok(prepared) => {
                    // An export is a one-off: start it with nothing kept from
                    // the previews, so their layouts don't sit in memory next
                    // to the export's (about half the peak of a long report).
                    let export = job.is_export();
                    if matches!(job, Job::Join { .. }) {
                        // The last job of this worker: it needs what it was
                        // sent once.
                        self.cache.clear();
                    }
                    if export {
                        typst::comemo::evict(0);
                    }
                    let out = docugrid_typeset::run_job(prepared, &job, Cancel::default());
                    // Typst keeps every layout it made, to reuse; keep only
                    // what the last few previews used, so memory stays flat.
                    typst::comemo::evict(if export { 0 } else { 10 });
                    answer(&job, out)
                }
                Err(message) => request_error(message),
            },
        }
    }

    fn prepare(
        &mut self,
        blobs: Vec<Vec<u8>>,
        new_data: Vec<Hash>,
        files: Vec<(String, Hash)>,
        fonts: Vec<FontRef>,
        figures: Vec<docugrid_typeset::Layer>,
        chunks: Option<docugrid_typeset::chunks::ChunkPlan>,
    ) -> Result<Prepared, String> {
        let mut blobs = blobs.into_iter();
        let markup = blobs.next().ok_or("no markup")?;
        let markup = String::from_utf8(markup).map_err(|_| "markup is not UTF-8")?;
        if blobs.len() != new_data.len() {
            return Err("data and hashes do not match".into());
        }
        for (bytes, want) in blobs.zip(new_data) {
            if hash(&bytes) != want {
                return Err("data does not match its hash".into());
            }
            if !self.cache.contains_key(&want) {
                self.cache_bytes += bytes.len() as u64;
                if self.cache_bytes > MAX_CACHE_BYTES {
                    return Err("too much font and picture data for one worker".into());
                }
                self.cache.insert(want, Bytes::new(bytes));
            }
        }
        let get = |h: &Hash| {
            self.cache
                .get(h)
                .cloned()
                .ok_or_else(|| "data that was never sent".to_owned())
        };
        let mut file_map = BTreeMap::new();
        for (path, h) in files {
            file_map.insert(path, get(&h)?.to_vec());
        }
        let mut font_list = Vec::with_capacity(fonts.len());
        for f in fonts {
            let font = Font::new(get(&f.hash)?, f.index).ok_or("a font that does not load")?;
            font_list.push(font);
        }
        Ok(Prepared {
            markup,
            files: file_map,
            fonts: font_list,
            figures,
            chunks,
        })
    }
}

fn request_error(message: String) -> Answer {
    (
        Response::Error {
            kind: ErrorKind::Request,
            messages: vec![message],
        },
        Vec::new(),
    )
}

fn answer(job: &Job, out: Result<JobOutput, TypesetError>) -> Answer {
    match out {
        Ok(JobOutput::Pdf {
            pdf,
            pages,
            warnings,
            layers,
        }) => (
            Response::Pdf {
                pages,
                warnings,
                layers,
            },
            vec![pdf],
        ),
        Ok(JobOutput::Preview { pages, page_count }) => (
            Response::Preview { page_count },
            pages.into_iter().map(String::into_bytes).collect(),
        ),
        Ok(JobOutput::Part { pdf, part }) => (Response::Part(part), vec![pdf]),
        Ok(JobOutput::PageMap(map)) => (Response::PageMap(map), Vec::new()),
        Ok(JobOutput::UsedFonts(list)) => (Response::UsedFonts(list), Vec::new()),
        Err(e) => {
            let (kind, messages) = match e {
                TypesetError::Compile(m) => (ErrorKind::Compile, m),
                TypesetError::Export(m) => (ErrorKind::Export, m),
                other => (
                    if job.is_export() {
                        ErrorKind::Export
                    } else {
                        ErrorKind::Compile
                    },
                    vec![other.to_string()],
                ),
            };
            (Response::Error { kind, messages }, Vec::new())
        }
    }
}
