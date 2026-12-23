//! Turns a voucher file into text, page by page.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use pdf_extract::{Document, PlainTextOutput, output_doc_page};

/// Vouchers weigh about 100 KB. Anything far bigger is a mistake and would
/// freeze the window while being read.
const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// The text of each page, or `None` for a damaged page.
pub type Pages = Vec<Option<String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    NotPdf,
    TooLarge,
    /// Missing, damaged or password-protected file.
    Unreadable,
}

pub fn read_pages(path: &Path) -> Result<Pages, ReadError> {
    let size = fs::metadata(path).map_err(|_| ReadError::Unreadable)?.len();
    if size > MAX_BYTES {
        return Err(ReadError::TooLarge);
    }
    pages_from_bytes(&fs::read(path).map_err(|_| ReadError::Unreadable)?)
}

pub fn pages_from_bytes(bytes: &[u8]) -> Result<Pages, ReadError> {
    // The header may be preceded by a few stray bytes.
    let head = &bytes[..bytes.len().min(1024)];
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(ReadError::NotPdf);
    }

    let (document, numbers) = catch(|| {
        let mut document = Document::load_mem(bytes).ok()?;
        if document.is_encrypted() {
            document.decrypt("").ok()?;
        }
        let numbers = document.get_pages().into_keys();
        Some((document, numbers))
    })
    .ok_or(ReadError::Unreadable)?;

    // One page at a time: the functions of the library that read a whole file
    // drop everything that follows a damaged page.
    let pages: Pages = numbers
        .map(|number| {
            catch(|| {
                let mut text = String::new();
                let mut output = PlainTextOutput::new(&mut text);
                output_doc_page(&document, &mut output, number).ok()?;
                Some(text)
            })
        })
        .collect();
    if pages.iter().all(Option::is_none) {
        return Err(ReadError::Unreadable);
    }
    Ok(pages)
}

/// The PDF library panics on some damaged files instead of returning an error.
///
/// A file built on purpose to loop forever overflows the stack, which cannot be
/// caught: the program stops, without having opened anything.
fn catch<T>(read: impl FnOnce() -> Option<T>) -> Option<T> {
    panic::catch_unwind(AssertUnwindSafe(read)).ok().flatten()
}

/// Call this first in every program that reads PDFs.
///
/// The PDF library quotes page text in its panic messages, codes included: this
/// reports where a panic happened, never what it said.
pub fn hide_panic_messages() {
    panic::set_hook(Box::new(|info| {
        if let Some(place) = info.location() {
            eprintln!("panic at {place}");
        }
    }));
}
