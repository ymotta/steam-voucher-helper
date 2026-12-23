//! Command line version. Same rules as the window: nothing opens unless asked.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use steam_voucher_helper::language::Language;
use steam_voucher_helper::reader::hide_panic_messages;
use steam_voucher_helper::session::Session;
use steam_voucher_helper::steam::open_in_browser;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Run(Options),
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    files: Vec<PathBuf>,
    list: bool,
    yes: bool,
}

/// `language` is changed by `--lang`, and used for the messages.
fn parse(
    args: impl IntoIterator<Item = OsString>,
    language: &mut Language,
) -> Result<Command, String> {
    let mut options = Options::default();
    let mut information = None;
    let mut only_files = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            _ if only_files => options.files.push(arg.into()),
            Some("--") => only_files = true,
            Some("-h" | "--help") => information = Some(Command::Help),
            Some("-V" | "--version") => information = Some(Command::Version),
            Some("-l" | "--list") => options.list = true,
            Some("-y" | "--yes") => options.yes = true,
            Some("--lang") => {
                let value = args.next();
                let tag = value.as_deref().and_then(OsStr::to_str);
                *language = tag
                    .and_then(Language::from_tag)
                    .ok_or(language.bad_language())?;
            }
            Some(other) if other.len() > 1 && other.starts_with('-') => {
                return Err(language.unknown_option(other));
            }
            _ => options.files.push(arg.into()),
        }
    }
    if let Some(command) = information {
        return Ok(command);
    }
    if options.files.is_empty() {
        return Err(language.no_file().into());
    }
    if options.list && options.yes {
        return Err(language.list_or_yes().into());
    }
    Ok(Command::Run(options))
}

/// Everything the command does to the outside world; replaced in tests.
struct Outside<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// Reads the answer to the confirmation; empty when there is nobody to answer.
    answer: &'a mut dyn FnMut() -> String,
    open: &'a mut dyn FnMut(&str) -> bool,
    sleep: &'a mut dyn FnMut(Duration),
}

/// Returns whether everything went well.
fn run(options: &Options, language: Language, outside: &mut Outside) -> io::Result<bool> {
    let mut session = Session::default();
    for file in &options.files {
        session.load(file);
    }
    for entry in session.entries() {
        writeln!(outside.out, "{}  {}", entry.code.as_str(), entry.file)?;
    }
    let notices = session.notices();
    for notice in &notices {
        writeln!(outside.err, "{}", language.notice(notice))?;
    }

    let total = session.entries().len();
    if total == 0 || options.list {
        return Ok(notices.is_empty());
    }

    if !options.yes {
        writeln!(outside.out, "\n{}", language.account_warning())?;
        write!(outside.out, "{}", language.confirm(total))?;
        outside.out.flush()?;
        if !Language::is_yes(&(outside.answer)()) {
            writeln!(outside.out, "{}", language.nothing_opened())?;
            return Ok(notices.is_empty());
        }
    }

    let mut now = Instant::now();
    session.start(now);
    loop {
        let wait = session.tick(now, &mut outside.open);
        let opened = total - session.to_open();
        match wait {
            Some(wait) => {
                writeln!(outside.out, "{}", language.page_opened(opened, total))?;
                (outside.sleep)(wait);
                now += wait;
            }
            None if session.to_open() == 0 => {
                writeln!(outside.out, "{}", language.page_opened(opened, total))?;
                writeln!(outside.out, "{}", language.check_tabs())?;
                return Ok(notices.is_empty());
            }
            None => {
                writeln!(outside.err, "{}", language.browser_failed(opened, total))?;
                return Ok(false);
            }
        }
    }
}

fn main() -> ExitCode {
    hide_panic_messages();
    let mut language = Language::current();
    let options = match parse(env::args_os().skip(1), &mut language) {
        Ok(Command::Help) => {
            print!("{}", language.help());
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("steam-voucher-helper-cli {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Command::Run(options)) => options,
        Err(message) => {
            eprintln!("{}", language.usage_error(&message));
            return ExitCode::from(2);
        }
    };

    let mut outside = Outside {
        out: &mut io::stdout(),
        err: &mut io::stderr(),
        answer: &mut || {
            let mut line = String::new();
            // An unreadable answer counts as a refusal.
            let _ = io::stdin().read_line(&mut line);
            line
        },
        open: &mut open_in_browser,
        sleep: &mut thread::sleep,
    };
    match run(&options, language, &mut outside) {
        Ok(true) => ExitCode::SUCCESS,
        // An error here means that the terminal is gone: nothing left to tell.
        Ok(false) | Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use steam_voucher_helper::session::INTERVAL;

    use super::*;

    fn parse_words(words: &[&str]) -> Result<Command, String> {
        parse(words.iter().map(OsString::from), &mut Language::French)
    }

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn parses_options_and_files_in_any_order() {
        assert_eq!(
            parse_words(&["a.pdf", "--list", "b.pdf"]),
            Ok(Command::Run(Options {
                files: files(&["a.pdf", "b.pdf"]),
                list: true,
                yes: false
            }))
        );
        assert_eq!(
            parse_words(&["-y", "--", "-l.pdf"]),
            Ok(Command::Run(Options {
                files: files(&["-l.pdf"]),
                list: false,
                yes: true
            }))
        );
        assert_eq!(parse_words(&["a.pdf", "-h"]), Ok(Command::Help));
        assert_eq!(parse_words(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn refuses_unclear_commands() {
        assert!(parse_words(&[]).is_err());
        assert!(parse_words(&["--yess", "a.pdf"]).is_err());
        assert!(parse_words(&["--list", "--yes", "a.pdf"]).is_err());
        assert!(parse_words(&["a.pdf", "--lang"]).is_err());
        assert!(parse_words(&["--lang", "de", "a.pdf"]).is_err());
    }

    #[test]
    fn the_language_option_applies_wherever_it_is() {
        for words in [["--lang", "en", "--help"], ["--help", "--lang", "en"]] {
            let mut language = Language::French;
            let command = parse(words.iter().map(OsString::from), &mut language);
            assert_eq!(command, Ok(Command::Help));
            assert_eq!(language, Language::English);
        }
    }

    #[derive(Default)]
    struct Seen {
        ok: bool,
        out: String,
        err: String,
        opened: Vec<String>,
        slept: Vec<Duration>,
    }

    fn run_with(options: Options, answer: &str, browser_works: bool) -> Seen {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut seen = Seen::default();
        seen.ok = run(
            &options,
            Language::French,
            &mut Outside {
                out: &mut out,
                err: &mut err,
                answer: &mut || answer.to_owned(),
                open: &mut |url| {
                    seen.opened.push(url.rsplit('=').next().unwrap().to_owned());
                    browser_works
                },
                sleep: &mut |time| seen.slept.push(time),
            },
        )
        .unwrap();
        seen.out = String::from_utf8(out).unwrap();
        seen.err = String::from_utf8(err).unwrap();
        seen
    }

    /// Three vouchers with made-up codes.
    fn example(list: bool, yes: bool) -> Options {
        Options {
            files: files(&["tests/data/example-vouchers.pdf"]),
            list,
            yes,
        }
    }

    #[test]
    fn list_opens_nothing() {
        let seen = run_with(example(true, false), "oui", true);
        assert!(seen.ok);
        assert!(seen.out.starts_with("ABCDE-12345-FGHJK  "));
        assert_eq!(seen.out.lines().count(), 3);
        assert!(seen.opened.is_empty());
    }

    #[test]
    fn only_a_clear_yes_opens_the_pages() {
        for refusal in ["", "\n", "non\n", "ok\n"] {
            let seen = run_with(example(false, false), refusal, true);
            assert!(seen.opened.is_empty(), "opened after {refusal:?}");
            assert!(seen.out.ends_with("Rien n'a été ouvert.\n"));
        }
        let seen = run_with(example(false, false), "O\r\n", true);
        assert_eq!(
            seen.opened,
            [
                "ABCDE-12345-FGHJK",
                "LMNPQ-67890-RSTUV",
                "WXYZA-24680-BCDEF"
            ]
        );
        assert_eq!(seen.slept, [INTERVAL; 2]);
        assert!(seen.ok);
    }

    #[test]
    fn yes_option_skips_the_question() {
        let seen = run_with(example(false, true), "", true);
        assert_eq!(seen.opened.len(), 3);
        assert!(!seen.out.contains("[o/N]"));
    }

    #[test]
    fn a_browser_failure_is_reported() {
        let seen = run_with(example(false, true), "", false);
        assert!(!seen.ok);
        assert_eq!(seen.opened.len(), 1);
        assert!(seen.err.contains("pages ouvertes : 0/3"));
    }

    #[test]
    fn a_missing_file_is_reported() {
        let options = Options {
            files: files(&["missing.pdf"]),
            ..Options::default()
        };
        let seen = run_with(options, "oui", true);
        assert!(!seen.ok);
        assert!(seen.err.starts_with("Attention, missing.pdf : "));
        assert!(seen.opened.is_empty());
    }
}
