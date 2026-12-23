//! Finds Steam codes and voucher numbers in plain text.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

/// Runs of letters, digits, underscores and hyphens. Matching whole runs first
/// means a longer key (`5x5` groups) can never be cut down to a shorter code.
static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w-]+").unwrap());
static CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}$").unwrap());
static VOUCHER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bBon\s+(\d{1,3})\s*/\s*(\d{1,3})\b").unwrap());
static ORDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"N°\s*([A-Z0-9]{4,})\b").unwrap());

/// A code shaped like `AAAAA-BBBBB-CCCCC`.
///
/// It can only be built by [`find_codes`], so holding one guarantees the format.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Code(String);

impl Code {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Codes are worth money: keep them out of logs and panic messages.
impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(*****-*****-*****)")
    }
}

/// Position of a voucher in its order, as printed on the page (« Bon 1/3 »).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voucher {
    pub order: Option<String>,
    pub index: u32,
    pub total: u32,
}

/// Returns the codes of `text` in reading order, without duplicates.
pub fn find_codes(text: &str) -> Vec<Code> {
    let text = normalize_hyphens(text);
    let mut codes = Vec::new();
    for run in RUN.find_iter(&text) {
        if CODE.is_match(run.as_str()) {
            let code = Code(run.as_str().to_owned());
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
    }
    codes
}

/// Reads the « Bon x/y » mark of a page, with its order number when present.
pub fn find_voucher(page: &str) -> Option<Voucher> {
    let mark = VOUCHER.captures(page)?;
    let index = mark[1].parse().ok()?;
    let total = mark[2].parse().ok()?;
    if index == 0 || index > total {
        return None;
    }
    let order = ORDER.captures(page).map(|c| c[1].to_owned());
    Some(Voucher {
        order,
        index,
        total,
    })
}

/// PDF fonts sometimes map the hyphen to one of its look-alikes.
fn normalize_hyphens(text: &str) -> String {
    text.replace(
        [
            '\u{ad}', '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2212}',
        ],
        "-",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        find_codes(text)
            .iter()
            .map(|c| c.as_str().to_owned())
            .collect()
    }

    #[test]
    fn finds_code_after_label() {
        assert_eq!(
            found("Votre\tcode:\tAAAAA-BBBB2-CCCC3\nComment"),
            ["AAAAA-BBBB2-CCCC3"]
        );
        assert_eq!(
            found("Votre code:AAAAA-BBBB2-CCCC3."),
            ["AAAAA-BBBB2-CCCC3"]
        );
    }

    #[test]
    fn keeps_order_and_drops_duplicates() {
        assert_eq!(
            found("ZZZZZ-ZZZZZ-ZZZZ1 AAAAA-AAAAA-AAAA2 ZZZZZ-ZZZZZ-ZZZZ1"),
            ["ZZZZZ-ZZZZZ-ZZZZ1", "AAAAA-AAAAA-AAAA2"]
        );
    }

    #[test]
    fn accepts_hyphen_look_alikes() {
        for hyphen in ['\u{ad}', '\u{2010}', '\u{2011}', '\u{2013}'] {
            let text = format!("AAAAA{hyphen}BBBBB{hyphen}CCCC1");
            assert_eq!(found(&text), ["AAAAA-BBBBB-CCCC1"]);
        }
    }

    #[test]
    fn ignores_longer_keys() {
        assert!(found("AAAAA-BBBBB-CCCCC-DDDDD-EEEEE").is_empty());
        assert!(found("AAAAA-BBBBB-CCCCC-DDDDD").is_empty());
    }

    #[test]
    fn ignores_text_that_only_looks_like_a_code() {
        assert!(found("hello-world-three").is_empty());
        assert!(found("XAAAAA-BBBBB-CCCCC").is_empty());
        assert!(found("AAAAA-BBBBB-CCCCCé").is_empty());
        assert!(found("AAAAA-BBBBB").is_empty());
        assert!(found("Validité: 31/12/2027, N°ABC123").is_empty());
    }

    #[test]
    fn reads_voucher_mark_and_order() {
        assert_eq!(
            find_voucher("REDUC\tFACTORY\t-\tN°ABC123\n\nValidité:\t31/12/2027\n Bon\n\n1/3"),
            Some(Voucher {
                order: Some("ABC123".into()),
                index: 1,
                total: 3
            })
        );
        assert_eq!(
            find_voucher("Bon 2/2"),
            Some(Voucher {
                order: None,
                index: 2,
                total: 2
            })
        );
    }

    #[test]
    fn a_date_or_a_nonsense_mark_is_not_a_voucher() {
        assert_eq!(find_voucher("Validité: 31/12/2027"), None);
        assert_eq!(find_voucher("Bon 0/3"), None);
        assert_eq!(find_voucher("Bon 4/3"), None);
    }

    #[test]
    fn debug_output_hides_the_code() {
        let codes = find_codes("AAAAA-BBBBB-CCCC1");
        assert!(!format!("{codes:?}").contains("AAAAA"));
    }
}
