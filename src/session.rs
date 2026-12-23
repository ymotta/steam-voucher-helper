//! What the user has loaded, and the run that opens one tab per code.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::codes::{Code, Voucher, find_codes, find_voucher};
use crate::reader::{Pages, ReadError, read_pages};
use crate::steam::redeem_url;

/// Pause between two tabs: Steam gets the codes one after the other, and there is
/// time to stop.
pub const INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    /// The page was opened. Whether Steam accepted the code is only shown there.
    Opened,
    /// The browser could not be started.
    Failed,
}

#[derive(Debug)]
pub struct Entry {
    pub code: Code,
    pub file: String,
    pub status: Status,
}

#[derive(Debug)]
struct Run {
    /// Fixed when the run starts: codes added later wait for another click.
    queue: VecDeque<usize>,
    next_at: Instant,
}

/// Vouchers numbered « x/y » together.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Order(String),
    /// Without an order number, the vouchers of a file are counted together.
    File(PathBuf),
}

/// The vouchers of a group that have the same total, by number.
///
/// Each voucher is followed on its own, whatever the file it comes from: a file
/// can be replaced, or downloaded again under another name.
#[derive(Debug, Default)]
struct Vouchers {
    codes: BTreeMap<u32, BTreeSet<Code>>,
    /// Vouchers whose code was never read, with the file to look at.
    unreadable: BTreeMap<u32, PathBuf>,
}

impl Vouchers {
    fn add(&mut self, index: u32, codes: &[Code], file: &Path) {
        if !codes.is_empty() {
            self.codes.entry(index).or_default().extend(codes.to_vec());
            self.unreadable.remove(&index);
        } else if !self.codes.contains_key(&index) {
            self.unreadable.insert(index, file.to_owned());
        }
    }

    fn absent(&self, total: u32) -> Vec<u32> {
        // Two purchases can share the same numbers. Each number then has two
        // codes, and one that has fewer codes than the others lacks a voucher.
        let expected = self.codes.values().map(BTreeSet::len).max().unwrap_or(1);
        (1..=total)
            .filter(|index| !self.unreadable.contains_key(index))
            .filter(|index| self.codes.get(index).map_or(0, BTreeSet::len) < expected)
            .collect()
    }
}

/// Something to know before activating. [`Language::notice`] puts it into words.
///
/// [`Language::notice`]: crate::language::Language::notice
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    File {
        file: PathBuf,
        problem: Problem,
    },
    MissingVouchers {
        group: Group,
        absent: Vec<u32>,
        total: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NotRead(ReadError),
    NoCode,
    DamagedPage(usize),
    /// Only the pages that may hold a voucher unknown to the rest of the file.
    PagesWithoutCode(Vec<usize>),
    /// The voucher is numbered, but its code was not found.
    UnreadableCode {
        index: u32,
        total: u32,
    },
}

#[derive(Debug, Default)]
pub struct Session {
    entries: Vec<Entry>,
    /// What is wrong with each file, as of the last time it was read.
    problems: Vec<(PathBuf, Problem)>,
    /// Numbered vouchers, by group and total.
    vouchers: BTreeMap<(Group, u32), Vouchers>,
    run: Option<Run>,
}

impl Session {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Number of codes that [`Session::start`] would open.
    pub fn to_open(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status != Status::Opened)
            .count()
    }

    /// Reads a file and adds its codes.
    pub fn load(&mut self, path: &Path) {
        self.add_file(path, read_pages(path));
    }

    /// Adds the codes of a file. Codes already listed keep their status.
    pub fn add_file(&mut self, file: impl AsRef<Path>, pages: Result<Pages, ReadError>) {
        let file = file.as_ref();
        // Read again, for instance after a new download: only the last time counts.
        self.problems.retain(|(path, _)| path != file);

        let problems = match pages {
            Ok(pages) => self.add_pages(file, &pages),
            Err(error) => vec![Problem::NotRead(error)],
        };
        let problems = problems.into_iter().map(|p| (file.to_owned(), p));
        self.problems.extend(problems);
    }

    /// Returns what is wrong with the pages.
    fn add_pages(&mut self, file: &Path, pages: &Pages) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut blank = Vec::new();
        let mut other = Vec::new();
        let mut found_any = false;
        let mut numbered = false;
        for (page, text) in (1..).zip(pages) {
            let Some(text) = text else {
                problems.push(Problem::DamagedPage(page));
                continue;
            };
            let codes = find_codes(text);
            if !codes.is_empty() {
                found_any = true;
            } else if text.trim().is_empty() {
                blank.push(page);
            } else {
                other.push(page);
            }
            if let Some(Voucher {
                order,
                index,
                total,
            }) = find_voucher(text)
            {
                numbered = true;
                let group = order.map_or_else(|| Group::File(file.to_owned()), Group::Order);
                let vouchers = self.vouchers.entry((group, total)).or_default();
                vouchers.add(index, &codes, file);
            }
            for code in codes {
                self.add_code(code, file);
            }
        }
        // A page without text can be the picture of a voucher. A page with text
        // is only suspect when the vouchers are not numbered.
        let mut suspect = blank;
        if !numbered {
            suspect.append(&mut other);
            suspect.sort_unstable();
        }
        if !found_any {
            problems.push(Problem::NoCode);
        } else if !suspect.is_empty() {
            problems.push(Problem::PagesWithoutCode(suspect));
        }
        problems
    }

    fn add_code(&mut self, code: Code, file: &Path) {
        if !self.entries.iter().any(|e| e.code == code) {
            self.entries.push(Entry {
                code,
                file: file_name(file),
                status: Status::Pending,
            });
        }
    }

    /// Everything the user should know before activating.
    pub fn notices(&self) -> Vec<Notice> {
        let mut notices = Vec::new();
        for (file, problem) in &self.problems {
            notices.push(Notice::File {
                file: file.clone(),
                problem: problem.clone(),
            });
        }
        for ((group, total), vouchers) in &self.vouchers {
            let total = *total;
            for (&index, file) in &vouchers.unreadable {
                notices.push(Notice::File {
                    file: file.clone(),
                    problem: Problem::UnreadableCode { index, total },
                });
            }
            let absent = vouchers.absent(total);
            if !absent.is_empty() {
                notices.push(Notice::MissingVouchers {
                    group: group.clone(),
                    absent,
                    total,
                });
            }
        }
        notices
    }

    /// Queues every code not opened yet. The first one opens at the next [`tick`].
    ///
    /// [`tick`]: Session::tick
    pub fn start(&mut self, now: Instant) {
        let queue: VecDeque<usize> = (0..self.entries.len())
            .filter(|&i| self.entries[i].status != Status::Opened)
            .collect();
        if !queue.is_empty() {
            self.run = Some(Run {
                queue,
                next_at: now,
            });
        }
    }

    /// Queues every code again, for instance after signing in to Steam.
    pub fn restart(&mut self, now: Instant) {
        for entry in &mut self.entries {
            entry.status = Status::Pending;
        }
        self.start(now);
    }

    pub fn stop(&mut self) {
        self.run = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Codes left in the current run, if there is one.
    pub fn remaining(&self) -> Option<usize> {
        self.run.as_ref().map(|run| run.queue.len())
    }

    /// Opens the next code when its time has come. Returns how long to wait
    /// before calling again, or `None` when nothing is running.
    pub fn tick(&mut self, now: Instant, open: impl FnMut(&str) -> bool) -> Option<Duration> {
        let run = self.run.as_mut()?;
        if now < run.next_at {
            return Some(run.next_at - now);
        }
        // A code may have been opened by hand since the run started.
        let next = loop {
            match run.queue.pop_front() {
                Some(i) if self.entries[i].status == Status::Opened => continue,
                other => break other,
            }
        };
        run.next_at = now + INTERVAL;
        let finished = run.queue.is_empty();

        let opened = next.is_some_and(|i| self.open_one(i, open));
        // If the browser does not start for one code, it will not for the others.
        if finished || !opened {
            self.run = None;
            return None;
        }
        Some(INTERVAL)
    }

    /// Opens one code now, even if it was opened before.
    pub fn open_one(&mut self, index: usize, mut open: impl FnMut(&str) -> bool) -> bool {
        let entry = &mut self.entries[index];
        let opened = open(&redeem_url(&entry.code));
        if opened {
            entry.status = Status::Opened;
        } else if entry.status != Status::Opened {
            entry.status = Status::Failed;
        }
        opened
    }
}

/// The part of a path that the user recognises.
pub fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(file: &str, problem: Problem) -> Notice {
        let file = file.into();
        Notice::File { file, problem }
    }

    const A: &str = "AAAAA-AAAAA-AAAA1";
    const B: &str = "BBBBB-BBBBB-BBBB2";
    const C: &str = "CCCCC-CCCCC-CCCC3";
    const D: &str = "DDDDD-DDDDD-DDDD4";

    fn page(order: &str, mark: &str, code: &str) -> Option<String> {
        Some(format!(
            "MAGASIN - N°{order}\nVotre code: {code}\nBon\n{mark}"
        ))
    }

    fn text(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    fn three_codes() -> Session {
        let mut session = Session::default();
        session.add_file(
            "bons.pdf",
            Ok(vec![
                page("ABC123", "1/3", A),
                page("ABC123", "2/3", B),
                page("ABC123", "3/3", C),
            ]),
        );
        session
    }

    /// Ticks at `now` and returns the codes opened.
    fn opened_at(session: &mut Session, now: Instant) -> Vec<String> {
        let mut urls = Vec::new();
        session.tick(now, |url| {
            urls.push(url.rsplit('=').next().unwrap().to_owned());
            true
        });
        urls
    }

    #[test]
    fn nothing_opens_before_start() {
        let mut session = three_codes();
        assert!(opened_at(&mut session, Instant::now()).is_empty());
        assert_eq!(session.to_open(), 3);
        assert!(session.notices().is_empty());
    }

    #[test]
    fn opens_each_code_once_with_a_pause() {
        let mut session = three_codes();
        let t = Instant::now();
        session.start(t);
        assert_eq!(opened_at(&mut session, t), [A]);
        assert!(opened_at(&mut session, t + INTERVAL / 2).is_empty());
        assert_eq!(opened_at(&mut session, t + INTERVAL), [B]);
        assert_eq!(opened_at(&mut session, t + INTERVAL * 2), [C]);
        assert_eq!(session.remaining(), None);

        session.start(t + INTERVAL * 3);
        assert!(opened_at(&mut session, t + INTERVAL * 3).is_empty());
    }

    #[test]
    fn stop_keeps_the_rest_for_later() {
        let mut session = three_codes();
        let t = Instant::now();
        session.start(t);
        opened_at(&mut session, t);
        session.stop();
        assert!(opened_at(&mut session, t + INTERVAL).is_empty());
        session.start(t + INTERVAL);
        assert_eq!(opened_at(&mut session, t + INTERVAL), [B]);
    }

    #[test]
    fn restart_opens_every_code_again() {
        let mut session = three_codes();
        let t = Instant::now();
        for i in 0..3 {
            session.open_one(i, |_| true);
        }
        assert_eq!(session.to_open(), 0);
        session.restart(t);
        assert_eq!(opened_at(&mut session, t), [A]);
        assert_eq!(opened_at(&mut session, t + INTERVAL), [B]);
        assert_eq!(opened_at(&mut session, t + INTERVAL * 2), [C]);
        assert_eq!(session.remaining(), None);
    }

    #[test]
    fn codes_added_during_a_run_wait_for_a_click() {
        let mut session = Session::default();
        session.add_file("a.pdf", Ok(vec![text(A), text(B)]));
        let t = Instant::now();
        session.start(t);
        opened_at(&mut session, t);
        session.add_file("c.pdf", Ok(vec![text(C)]));
        assert_eq!(opened_at(&mut session, t + INTERVAL), [B]);
        assert!(opened_at(&mut session, t + INTERVAL * 2).is_empty());
        assert_eq!(session.to_open(), 1);
    }

    #[test]
    fn a_code_opened_by_hand_is_skipped_by_the_run() {
        let mut session = three_codes();
        let t = Instant::now();
        session.start(t);
        opened_at(&mut session, t);
        session.open_one(1, |_| true);
        assert_eq!(opened_at(&mut session, t + INTERVAL), [C]);
    }

    #[test]
    fn same_file_again_changes_nothing() {
        let mut session = three_codes();
        session.open_one(0, |_| true);
        session.add_file("bons.pdf", Ok(vec![page("ABC123", "1/3", A)]));
        assert_eq!(session.entries().len(), 3);
        assert_eq!(session.entries()[0].status, Status::Opened);
        assert_eq!(session.to_open(), 2);
    }

    #[test]
    fn a_browser_failure_stops_the_run_and_can_be_retried() {
        let mut session = three_codes();
        let t = Instant::now();
        session.start(t);
        assert_eq!(session.tick(t, |_| false), None);
        assert_eq!(session.entries()[0].status, Status::Failed);
        assert_eq!(session.entries()[1].status, Status::Pending);
        assert_eq!(session.remaining(), None);
        session.start(t);
        assert_eq!(opened_at(&mut session, t), [A]);
    }

    #[test]
    fn reports_a_voucher_whose_code_is_unreadable() {
        let mut session = Session::default();
        session.add_file(
            "bons.pdf",
            Ok(vec![
                page("ABC123", "1/2", A),
                page("ABC123", "2/2", "illisible"),
            ]),
        );
        assert_eq!(
            session.notices(),
            [notice(
                "bons.pdf",
                Problem::UnreadableCode { index: 2, total: 2 }
            )]
        );
    }

    #[test]
    fn a_voucher_stays_unreadable_until_its_code_is_read() {
        let unreadable = [notice(
            "bon.pdf",
            Problem::UnreadableCode { index: 2, total: 2 },
        )];
        let mut session = Session::default();
        let damaged = vec![page("ABC123", "1/2", A), page("ABC123", "2/2", "illisible")];
        session.add_file("bon.pdf", Ok(damaged.clone()));
        assert_eq!(session.notices(), unreadable);

        // Another order, saved under the same name.
        session.add_file("bon.pdf", Ok(vec![page("DEF456", "1/1", C)]));
        assert_eq!(session.notices(), unreadable);

        // The same order, downloaded again under another name.
        let good = vec![page("ABC123", "1/2", A), page("ABC123", "2/2", B)];
        session.add_file("bon (1).pdf", Ok(good));
        assert!(session.notices().is_empty());
        session.add_file("bon.pdf", Ok(damaged));
        assert!(session.notices().is_empty());
    }

    #[test]
    fn an_order_can_number_its_vouchers_several_times() {
        let missing = |total| Notice::MissingVouchers {
            group: Group::Order("ABC123".into()),
            absent: vec![2],
            total,
        };
        // One voucher of two, then all three of another kind.
        let mut session = Session::default();
        session.add_file("20.pdf", Ok(vec![page("ABC123", "1/2", A)]));
        let others = vec![
            page("ABC123", "1/3", B),
            page("ABC123", "2/3", C),
            page("ABC123", "3/3", D),
        ];
        session.add_file("50.pdf", Ok(others));
        assert_eq!(session.notices(), [missing(2)]);

        // One voucher of two, then both of another kind.
        let mut session = Session::default();
        session.add_file("20.pdf", Ok(vec![page("ABC123", "1/2", A)]));
        let others = vec![page("ABC123", "1/2", B), page("ABC123", "2/2", C)];
        session.add_file("50.pdf", Ok(others));
        assert_eq!(session.notices(), [missing(2)]);
        session.add_file("20 (1).pdf", Ok(vec![page("ABC123", "2/2", D)]));
        assert!(session.notices().is_empty());
    }

    #[test]
    fn reports_missing_vouchers_until_the_other_files_arrive() {
        let mut session = Session::default();
        session.add_file("1.pdf", Ok(vec![page("ABC123", "1/3", A)]));
        assert_eq!(
            session.notices(),
            [Notice::MissingVouchers {
                group: Group::Order("ABC123".into()),
                absent: vec![2, 3],
                total: 3
            }]
        );
        session.add_file("2.pdf", Ok(vec![page("ABC123", "2/3", B)]));
        session.add_file("3.pdf", Ok(vec![page("ABC123", "3/3", C)]));
        assert!(session.notices().is_empty());
    }

    #[test]
    fn reports_missing_vouchers_without_an_order_number() {
        let mut session = Session::default();
        let first = format!("Votre code: {A}\nBon 1/3");
        let last = format!("Votre code: {C}\nBon 3/3");
        let terms = text("Conditions");
        session.add_file("bons.pdf", Ok(vec![text(&first), terms, text(&last)]));
        assert_eq!(
            session.notices(),
            [Notice::MissingVouchers {
                group: Group::File("bons.pdf".into()),
                absent: vec![2],
                total: 3
            }]
        );
    }

    #[test]
    fn files_with_the_same_name_are_counted_apart() {
        let mut session = Session::default();
        let first = format!("Votre code: {A}\nBon 1/2");
        let second = format!("Votre code: {B}\nBon 2/2");
        session.add_file("may/bon.pdf", Ok(vec![text(&first)]));
        session.add_file("june/bon.pdf", Ok(vec![text(&second)]));
        assert_eq!(session.entries().len(), 2);
        assert_eq!(session.notices().len(), 2);
    }

    #[test]
    fn a_file_read_again_replaces_its_notices() {
        let mut session = Session::default();
        let good = format!("Votre code: {A}\nBon 1/1");
        session.add_file("bon.pdf", Err(ReadError::Unreadable));
        session.add_file("bon.pdf", Ok(vec![text(&good)]));
        assert_eq!(session.entries().len(), 1);
        assert!(session.notices().is_empty());

        session.add_file("bon.pdf", Err(ReadError::Unreadable));
        assert_eq!(session.entries().len(), 1);
        assert_eq!(
            session.notices(),
            [notice("bon.pdf", Problem::NotRead(ReadError::Unreadable))]
        );
    }

    #[test]
    fn reading_a_file_again_keeps_the_count_of_its_order() {
        let mut session = Session::default();
        session.add_file("bon.pdf", Ok(vec![page("ABC123", "1/2", A)]));
        session.add_file("bon.pdf", Ok(vec![page("DEF456", "1/1", B)]));
        assert_eq!(
            session.notices(),
            [Notice::MissingVouchers {
                group: Group::Order("ABC123".into()),
                absent: vec![2],
                total: 2
            }]
        );
    }

    #[test]
    fn reports_the_pages_that_may_hide_a_voucher() {
        let mut session = Session::default();
        let image = text("Votre code:");
        session.add_file("a.pdf", Ok(vec![text(A), text(" \n"), None, image]));
        assert_eq!(
            session.notices(),
            [
                notice("a.pdf", Problem::DamagedPage(3)),
                notice("a.pdf", Problem::PagesWithoutCode(vec![2, 4])),
            ]
        );

        // The vouchers are numbered: a page with other text means nothing, but
        // a page without text may be the picture of another voucher.
        let mut session = Session::default();
        let terms = text("Conditions");
        session.add_file("b.pdf", Ok(vec![page("ABC123", "1/1", B), terms]));
        assert!(session.notices().is_empty());
        session.add_file("c.pdf", Ok(vec![page("DEF456", "1/1", C), text(" \n")]));
        assert_eq!(
            session.notices(),
            [notice("c.pdf", Problem::PagesWithoutCode(vec![2]))]
        );
    }

    #[test]
    fn reports_files_without_codes_once() {
        let mut session = Session::default();
        session.add_file("facture.pdf", Ok(vec![text("Merci")]));
        session.add_file("facture.pdf", Ok(vec![text("Merci")]));
        session.add_file("photo.jpg", Err(ReadError::NotPdf));
        assert_eq!(
            session.notices(),
            [
                notice("facture.pdf", Problem::NoCode),
                notice("photo.jpg", Problem::NotRead(ReadError::NotPdf)),
            ]
        );
        assert!(session.entries().is_empty());
    }

    #[test]
    fn clear_forgets_everything_and_stops() {
        let mut session = three_codes();
        let t = Instant::now();
        session.start(t);
        session.clear();
        assert!(opened_at(&mut session, t).is_empty());
        assert!(session.entries().is_empty());
        assert!(session.notices().is_empty());
    }
}
