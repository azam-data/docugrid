//! What stands on the clipboard, read into the report's own blocks: HTML
//! from Word, Excel, a web page or DocuGrid itself, plain text, and the
//! pictures in Word's RTF. `paste_ops.rs` puts it in the document.

mod html;
mod look;
mod read;
mod rtf;
mod wordlists;

pub(crate) use read::{
    Copied, CopiedPicture, CopiedTable, How, LeftOut, Part, block, read_html, read_text,
};
pub(crate) use rtf::pictures as rtf_pictures;
