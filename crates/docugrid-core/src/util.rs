//! Small helpers: dates, links, base64, path scrubbing.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use docugrid_typeset::PdfDate;
use docugrid_typeset::theme::Day;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Reads one of the app's own small JSON files; `None` when it isn't there
/// or doesn't read.
pub(crate) fn read_json<T: DeserializeOwned>(path: &Path, max_bytes: usize) -> Option<T> {
    let bytes = dgd_vault::read_limited(path, max_bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Writes one of the app's own small JSON files, whole or not at all.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let json = serde_json::to_vec(value)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    dgd_vault::write_atomic(path, &json)
}

/// `text` as part of a file's name: signs that Windows refuses are `_`, and
/// at most 80 characters.
pub(crate) fn file_name_part(text: &str) -> String {
    let refused = |c: char| c.is_control() || "<>:\"/\\|?*".contains(c);
    let name: String = text.replace(refused, "_").chars().take(80).collect();
    name.trim().trim_end_matches('.').to_owned()
}

/// A time as milliseconds since 1970 (UTC).
pub(crate) fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

pub(crate) fn now_ms() -> u64 {
    millis(SystemTime::now())
}

/// Today by the PC's own clock and time zone.
#[must_use]
pub(crate) fn today() -> Day {
    use chrono::Datelike as _;
    let now = chrono::Local::now().date_naive();
    Day {
        year: now.year(),
        month: u8::try_from(now.month()).unwrap_or(1),
        day: u8::try_from(now.day()).unwrap_or(1),
    }
}

/// The current UTC time as a PDF timestamp.
#[must_use]
pub fn pdf_date_now() -> PdfDate {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    PdfDate {
        year: i32::try_from(year).unwrap_or(2026),
        month: u8::try_from(month).unwrap_or(1),
        day: u8::try_from(day).unwrap_or(1),
        hour: u8::try_from(rem / 3600).unwrap_or(0),
        minute: u8::try_from(rem % 3600 / 60).unwrap_or(0),
        second: u8::try_from(rem % 60).unwrap_or(0),
    }
}

/// Whether a link may be opened outside the app: `https://` with a host,
/// or `mailto:`. Nothing with spaces, control characters or credentials.
#[must_use]
pub fn is_openable_link(url: &str) -> bool {
    if url.len() > 2048 || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if let Some(rest) = url.strip_prefix("mailto:") {
        return !rest.is_empty() && rest.contains('@') && !rest.contains(['<', '>', '"']);
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
        && !authority.contains('@')
        && !authority.contains('\\')
        && authority
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// The file name of a path, for showing to the user.
#[must_use]
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Replaces every given path (and its parent folder) in `message` by the
/// file name alone, so error text from libraries never carries a full path
/// to the frontend.
#[must_use]
pub fn scrub_paths<'a>(message: &str, paths: impl IntoIterator<Item = &'a Path>) -> String {
    let mut out = message.to_owned();
    for p in paths {
        let full = p.to_string_lossy();
        if !full.is_empty() {
            out = out.replace(full.as_ref(), &file_name(p));
        }
        if let Some(parent) = p.parent() {
            let dir = parent.to_string_lossy();
            if dir.len() > 1 {
                out = out.replace(dir.as_ref(), "…");
            }
        }
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(B64[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decodes standard base64 (padding optional, no line breaks); `None` when
/// the text is not base64.
#[must_use]
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for chunk in text.as_bytes().chunks(4) {
        let mut n = 0u32;
        for &c in chunk {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            n = (n << 6) | u32::from(v);
        }
        n <<= 6 * (4 - chunk.len());
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert!(is_openable_link("https://example.com/a?b#c"));
        assert!(is_openable_link("mailto:a@b.org"));
        for bad in [
            "http://example.com",
            "javascript:alert(1)",
            "https://user:pw@host",
            "https://",
            "https://a b",
            "file:///C:/x",
            "https://host\\x",
            "data:text/html,x",
        ] {
            assert!(!is_openable_link(bad), "{bad}");
        }
    }

    #[test]
    fn base64_decodes_what_it_encodes() {
        for bytes in [&b""[..], b"f", b"fo", b"foo", b"foob", &[0, 255, 254, 1]] {
            assert_eq!(base64_decode(&base64(bytes)).as_deref(), Some(bytes));
        }
        for bad in ["a", "Zg==Zg", "Zm9v\n", "Zm9v YmFy", "Zm-_"] {
            assert_eq!(base64_decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn scrubbing_keeps_only_the_file_name() {
        let p = Path::new("/home/someone/secret/q3.csv");
        let m = scrub_paths("cannot read /home/someone/secret/q3.csv here", [p]);
        assert_eq!(m, "cannot read q3.csv here");
    }

    #[test]
    fn today_is_sane() {
        let d = pdf_date_now();
        assert!(d.year >= 2026 && (1..=12).contains(&d.month) && (1..=31).contains(&d.day));
    }
}
