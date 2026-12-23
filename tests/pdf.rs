//! Reads real PDF bytes, from an example whose codes are made up.

use steam_voucher_helper::codes::find_voucher;
use steam_voucher_helper::reader::{ReadError, pages_from_bytes, read_pages};
use steam_voucher_helper::session::{Group, Notice, Problem, Session};

/// Three vouchers of one order, one per page.
const EXAMPLE: &[u8] = include_bytes!("data/example-vouchers.pdf");

fn load(bytes: &[u8]) -> Session {
    let mut session = Session::default();
    session.add_file("bons.pdf", pages_from_bytes(bytes));
    session
}

fn codes(session: &Session) -> Vec<&str> {
    session.entries().iter().map(|e| e.code.as_str()).collect()
}

/// Replaces the `nth` occurrence of `from`, without moving anything else.
fn replace(from: &str, nth: usize, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut bytes = EXAMPLE.to_vec();
    let at = (0..bytes.len())
        .filter(|&i| bytes[i..].starts_with(from.as_bytes()))
        .nth(nth)
        .unwrap();
    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
    bytes
}

#[test]
fn reads_one_code_per_page() {
    let session = load(EXAMPLE);
    assert_eq!(
        codes(&session),
        [
            "ABCDE-12345-FGHJK",
            "LMNPQ-67890-RSTUV",
            "WXYZA-24680-BCDEF"
        ]
    );
    assert!(session.notices().is_empty());
}

#[test]
fn a_damaged_page_does_not_hide_the_others() {
    // The PDF library panics on a page without a size.
    let session = load(&replace("/MediaBox", 1, "/MediaBoy"));
    assert_eq!(codes(&session), ["ABCDE-12345-FGHJK", "WXYZA-24680-BCDEF"]);
    assert_eq!(
        session.notices(),
        [
            Notice::File {
                file: "bons.pdf".into(),
                problem: Problem::DamagedPage(2)
            },
            Notice::MissingVouchers {
                group: Group::Order("ABC123".into()),
                absent: vec![2],
                total: 3
            }
        ]
    );
}

#[test]
fn rejects_other_files() {
    assert_eq!(pages_from_bytes(b""), Err(ReadError::NotPdf));
    assert_eq!(pages_from_bytes(b"PK\x03\x04 docx"), Err(ReadError::NotPdf));
    assert_eq!(
        pages_from_bytes(b"%PDF-1.4\nnothing else"),
        Err(ReadError::Unreadable)
    );
    assert_eq!(
        read_pages("does-not-exist.pdf".as_ref()),
        Err(ReadError::Unreadable)
    );
    // A folder can be dropped on the window too.
    assert_eq!(read_pages("src".as_ref()), Err(ReadError::Unreadable));
}

/// Whatever the damage, the program survives and never loses a code silently.
#[test]
fn a_damaged_file_never_loses_a_code_silently() {
    let cut = (0..EXAMPLE.len()).map(|end| EXAMPLE[..end].to_vec());
    let changed = (0..EXAMPLE.len()).map(|at| {
        let mut bytes = EXAMPLE.to_vec();
        bytes[at] = b'9';
        bytes
    });
    for (i, bytes) in cut.chain(changed).enumerate() {
        let session = load(&bytes);
        assert!(
            session.entries().len() == 3 || !session.notices().is_empty(),
            "case {i}: {} codes and no notice",
            session.entries().len()
        );
    }
}

/// Run by hand on a real voucher file; prints counts only:
/// `$env:VOUCHER_PDF = "C:\path\file.pdf"; cargo test -- --ignored --nocapture`
#[test]
#[ignore = "needs VOUCHER_PDF"]
fn reads_a_real_voucher_file() {
    let path = std::env::var("VOUCHER_PDF").expect("set VOUCHER_PDF");
    let pages = read_pages(path.as_ref()).unwrap();
    let vouchers = pages
        .iter()
        .flatten()
        .filter(|page| find_voucher(page).is_some())
        .count();
    let mut session = Session::default();
    session.load(path.as_ref());
    println!("{} pages, {vouchers} vouchers", pages.len());
    assert!(vouchers > 0);
    assert_eq!(session.entries().len(), vouchers);
    assert!(session.notices().is_empty());
}
