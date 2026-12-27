//! Template files (Phase 12): reading one with the pictures beside it, and
//! the list of templates to pick from, which are those in the `templates`
//! folder beside the program.
//!
//! A template in that folder is a `.json` file, in a folder of its own with
//! its pictures (as the shipped ones are) or loose. The list names each by
//! its place there, such as `internal-memo/internal-memo.json`: its `id`.

use std::path::{Path, PathBuf};

use dgd_vault::read_limited;
use serde_json::Value;

use super::{Built, FORMAT, MAX_IMAGE_BYTES, MAX_TEMPLATE_BYTES, Report, check};

/// Most templates listed.
pub const MAX_LISTED: usize = 200;

/// A template in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Where it is in the folder, with `/` between the parts.
    pub id: String,
    /// The file.
    pub path: PathBuf,
    /// Its name, or its file's when it has none.
    pub name: String,
    /// What it is for.
    pub description: String,
}

/// Where the app and `dgd` look for templates: the `templates` folder beside
/// the program (or `DOCUGRID_TEMPLATES`, for development).
#[must_use]
pub fn default_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("DOCUGRID_TEMPLATES") {
        return Some(dir.into());
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("templates"))
}

/// The templates in `dir`, by name; none when there is no such folder. A
/// file that isn't valid JSON is listed too, since [`load`] says what is
/// wrong with it, but JSON of another kind isn't.
#[must_use]
pub fn list(dir: &Path) -> Vec<Listed> {
    let mut found = Vec::new();
    for (name, path) in entries(dir) {
        if path.is_dir() {
            for (file, path) in entries(&path) {
                found.extend(listed(format!("{name}/{file}"), path));
            }
        } else {
            found.extend(listed(name, path));
        }
        if found.len() >= MAX_LISTED {
            found.truncate(MAX_LISTED);
            break;
        }
    }
    found.sort_by_cached_key(|t| (t.name.to_lowercase(), t.id.clone()));
    found
}

/// The file of the template that [`list`] gives as `id`.
#[must_use]
pub fn find(dir: &Path, id: &str) -> Option<PathBuf> {
    let found = list(dir).into_iter().find(|t| t.id == id)?;
    Some(found.path)
}

/// Reads and checks a template file with its pictures.
///
/// # Errors
/// The file can't be read or is too large.
pub fn load(path: &Path) -> Result<(Report, Option<Built>), String> {
    let bytes = read_limited(path, MAX_TEMPLATE_BYTES).map_err(|e| e.to_string())?;
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut read_image = |name: &str| {
        let path = dir.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() => {}
            Ok(_) => return Err("it isn't a plain file".to_owned()),
            Err(_) => return Err("there is no such file".to_owned()),
        }
        read_limited(&path, MAX_IMAGE_BYTES).map_err(|e| e.to_string())
    };
    Ok(check(&bytes, &mut read_image))
}

/// The files and folders of `dir`, by name.
fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let read = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let named = read.filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())));
    let mut out: Vec<_> = named.collect();
    out.sort();
    out
}

fn listed(id: String, path: PathBuf) -> Option<Listed> {
    let json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !json || !path.is_file() {
        return None;
    }
    let bytes = read_limited(&path, MAX_TEMPLATE_BYTES).unwrap_or_default();
    let value: Option<Value> = serde_json::from_slice(&bytes).ok();
    if value.as_ref().is_some_and(|v| v["format"] != FORMAT) {
        return None;
    }
    let text = |key: &str, most: usize| -> String {
        let text = value.as_ref().and_then(|v| v[key].as_str());
        text.unwrap_or_default().trim().chars().take(most).collect()
    };
    let mut name = text("name", 80);
    if name.is_empty() {
        name = path.file_stem()?.to_string_lossy().into_owned();
    }
    Some(Listed {
        description: text("description", 300),
        id,
        path,
        name,
    })
}
