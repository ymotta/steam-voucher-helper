//! Every text shown to the user, with its two languages side by side.

use crate::language::Language;
use crate::reader::ReadError;
use crate::session::{Group, Notice, Problem, file_name};

/// Declares texts that never change: `name: "French", "English";`
macro_rules! texts {
    ($($name:ident: $french:expr, $english:expr;)*) => {
        impl Language {
            $(pub fn $name(self) -> &'static str {
                self.choose($french, $english)
            })*
        }
    };
}

// Window and command line.
texts! {
    account_warning:
        "Les codes sont activés sur le compte Steam connecté dans votre navigateur. C'est définitif.",
        "Codes are redeemed on the Steam account signed in to your browser. This cannot be undone.";
}

// Window.
texts! {
    drop_here: "Glissez vos PDF ici", "Drop your PDFs here";
    supported: "Pour les bons Steam de BoursoBank The Corner", "For Steam vouchers from BoursoBank The Corner";
    choose_files: "Choisir des PDF…", "Choose PDFs…";
    check_account: "Vérifier le compte connecté", "Check which account is signed in";
    stop: "Arrêter", "Stop";
    open_all_again: "Tout rouvrir", "Open all again";
    clear: "Vider la liste", "Clear the list";

    open: "Ouvrir", "Open";
    open_again: "Rouvrir", "Open again";
    retry: "Réessayer", "Try again";
    pending: "à ouvrir", "not opened yet";
    opened: "ouvert", "opened";
    no_browser: "navigateur introuvable", "browser not found";

    opened_means:
        "« ouvert » veut dire que la page Steam a été ouverte. Le résultat s'affiche dans l'onglet du \
         navigateur. Si Steam demande de vous connecter, faites-le, puis rouvrez les codes.",
        "“opened” means that the Steam page was opened. The result is shown in the browser tab. \
         If Steam asks you to sign in, do so, then open the codes again.";
}

// Command line.
texts! {
    help: "\
Active les bons d'achat Steam reçus en PDF.
Pour les bons Steam de BoursoBank The Corner.

Utilisation : steam-voucher-helper-cli [OPTIONS] FICHIER.pdf...

Affiche les codes trouvés, demande confirmation, puis ouvre la page Steam de
chaque code dans le navigateur par défaut, un par seconde. Le navigateur
doit déjà être connecté à Steam. Le résultat s'affiche dans chaque onglet.

Options :
  -l, --list         affiche les codes sans rien ouvrir
  -y, --yes          ouvre les pages sans demander confirmation
      --lang fr|en   choisit la langue des messages
  -h, --help         affiche cette aide
  -V, --version      affiche la version

Code de retour : 0 si tout va bien, 1 en cas d'avertissement ou d'échec,
2 si la commande est mal écrite.
", "\
Redeems Steam vouchers received as PDF files.
For Steam vouchers from BoursoBank The Corner.

Usage: steam-voucher-helper-cli [OPTIONS] FILE.pdf...

Lists the codes found, asks for confirmation, then opens the Steam page of each
code in the default browser, one per second. The browser must already be
signed in to Steam. The result is shown in each tab.

Options:
  -l, --list         list the codes without opening anything
  -y, --yes          open the pages without asking for confirmation
      --lang fr|en   choose the language of the messages
  -h, --help         show this help
  -V, --version      show the version

Exit code: 0 if all went well, 1 after a warning or a failure, 2 if the command
is not valid.
";
    nothing_opened: "Rien n'a été ouvert.", "Nothing was opened.";
    check_tabs: "Vérifiez le résultat dans chaque onglet du navigateur.", "Check the result in each browser tab.";
    no_file: "aucun fichier indiqué", "no file given";
    list_or_yes: "--list et --yes ne vont pas ensemble", "--list and --yes cannot be used together";
    bad_language: "--lang attend fr ou en", "--lang expects fr or en";
}

impl Language {
    fn choose<T>(self, french: T, english: T) -> T {
        match self {
            Self::French => french,
            Self::English => english,
        }
    }

    /// « 1 code », « 2 codes »…
    fn codes(self, count: usize) -> String {
        let one = self.choose(count < 2, count == 1);
        format!("{count} code{}", if one { "" } else { "s" })
    }

    pub fn redeem(self, count: usize) -> String {
        format!("{} {}", self.choose("Activer", "Redeem"), self.codes(count))
    }

    pub fn left_to_open(self, count: usize) -> String {
        let codes = self.codes(count);
        self.choose(
            format!("Encore {codes} à ouvrir…"),
            format!("{codes} left to open…"),
        )
    }

    pub fn window_stopped(self) -> &'static str {
        self.choose(
            "Le programme a dû s'arrêter, peut-être à cause du pilote graphique. Si des pages Steam ont \
             été ouvertes, vérifiez leur résultat dans le navigateur.\n\n\
             La version en ligne de commande, steam-voucher-helper-cli, fonctionne sans fenêtre.",
            "The program had to stop, maybe because of the graphics driver. If Steam pages were opened, \
             check their result in the browser.\n\n\
             The command line version, steam-voucher-helper-cli, works without a window.",
        )
    }

    pub fn window_failed(self, error: &str) -> String {
        self.choose(
            format!(
                "La fenêtre n'a pas pu s'ouvrir : {error}\n\n\
                 La version en ligne de commande, steam-voucher-helper-cli, fonctionne sans fenêtre."
            ),
            format!(
                "The window could not be opened: {error}\n\n\
                 The command line version, steam-voucher-helper-cli, works without a window."
            ),
        )
    }

    pub fn confirm(self, count: usize) -> String {
        format!(
            "{}{} ",
            self.redeem(count),
            self.choose(" ? [o/N]", "? [y/N]")
        )
    }

    /// Accepts a yes in both languages, whichever is in use. All else is a no.
    pub fn is_yes(answer: &str) -> bool {
        matches!(
            answer.trim().to_lowercase().as_str(),
            "o" | "oui" | "y" | "yes"
        )
    }

    pub fn page_opened(self, number: usize, total: usize) -> String {
        format!("Page {number}/{total} {}", self.choose("ouverte", "opened"))
    }

    pub fn browser_failed(self, opened: usize, total: usize) -> String {
        self.choose(
            format!("Le navigateur n'a pas pu être lancé (pages ouvertes : {opened}/{total})."),
            format!("The browser could not be started (pages opened: {opened}/{total})."),
        )
    }

    pub fn unknown_option(self, option: &str) -> String {
        self.choose(
            format!("option inconnue : {option}"),
            format!("unknown option: {option}"),
        )
    }

    pub fn usage_error(self, message: &str) -> String {
        self.choose(
            format!("Erreur : {message}.\nAide : steam-voucher-helper-cli --help"),
            format!("Error: {message}.\nHelp: steam-voucher-helper-cli --help"),
        )
    }

    pub fn notice(self, notice: &Notice) -> String {
        let (about, problem) = match notice {
            Notice::File { file, problem } => (file_name(file), self.problem(problem)),
            Notice::MissingVouchers {
                group,
                absent,
                total,
            } => (self.group(group), self.missing(absent, *total)),
        };
        self.choose(
            format!("Attention, {about} : {problem}."),
            format!("Warning, {about}: {problem}."),
        )
    }

    fn problem(self, problem: &Problem) -> String {
        match problem {
            Problem::NotRead(error) => self.read_error(*error).into(),
            Problem::NoCode => self.choose("aucun code trouvé", "no code found").into(),
            Problem::DamagedPage(page) => self.choose(
                format!("la page {page} est abîmée et n'a pas pu être lue"),
                format!("page {page} is damaged and could not be read"),
            ),
            Problem::PagesWithoutCode(pages) => {
                let several = pages.len() > 1;
                let pages = list(pages);
                if several {
                    self.choose(
                        format!("les pages {pages} n'ont pas de code, un bon peut manquer"),
                        format!("pages {pages} have no code, a voucher may be missing"),
                    )
                } else {
                    self.choose(
                        format!("la page {pages} n'a pas de code, un bon peut manquer"),
                        format!("page {pages} has no code, a voucher may be missing"),
                    )
                }
            }
            Problem::UnreadableCode { index, total } => self.choose(
                format!("le code du bon {index}/{total} n'a pas pu être lu"),
                format!("the code of voucher {index}/{total} could not be read"),
            ),
        }
    }

    fn read_error(self, error: ReadError) -> &'static str {
        match error {
            ReadError::NotPdf => self.choose("ce n'est pas un PDF", "this is not a PDF file"),
            ReadError::TooLarge => self.choose(
                "fichier trop gros pour un bon d'achat",
                "this file is too large for a voucher",
            ),
            ReadError::Unreadable => self.choose(
                "fichier illisible (abîmé ou protégé)",
                "this file cannot be read (damaged or protected)",
            ),
        }
    }

    fn group(self, group: &Group) -> String {
        match group {
            Group::Order(order) => format!("{} {order}", self.choose("commande", "order")),
            Group::File(file) => format!(
                "{} ({})",
                file_name(file),
                self.choose("sans numéro de commande", "no order number")
            ),
        }
    }

    fn missing(self, absent: &[u32], total: u32) -> String {
        let numbers = list(absent);
        if absent.len() > 1 {
            self.choose(
                format!("il manque les bons {numbers} sur {total}"),
                format!("vouchers {numbers} of {total} are missing"),
            )
        } else {
            self.choose(
                format!("il manque le bon {numbers} sur {total}"),
                format!("voucher {numbers} of {total} is missing"),
            )
        }
    }
}

fn list(numbers: &[impl ToString]) -> String {
    let numbers: Vec<String> = numbers.iter().map(ToString::to_string).collect();
    numbers.join(", ")
}

#[cfg(test)]
mod tests {
    use Language::{English, French};

    use super::*;

    #[test]
    fn counts_follow_the_grammar() {
        assert_eq!(French.redeem(1), "Activer 1 code");
        assert_eq!(French.confirm(2), "Activer 2 codes ? [o/N] ");
        assert_eq!(English.redeem(1), "Redeem 1 code");
        assert_eq!(English.confirm(2), "Redeem 2 codes? [y/N] ");
    }

    #[test]
    fn only_a_clear_yes_is_a_yes() {
        for yes in ["o", "O\r\n", "oui\n", "y", "Yes\n"] {
            assert!(Language::is_yes(yes), "{yes:?}");
        }
        for no in ["", "\n", "n", "non", "no", "ok", "oy"] {
            assert!(!Language::is_yes(no), "{no:?}");
        }
    }

    #[test]
    fn notices_name_the_file_or_the_order() {
        let notice = Notice::File {
            file: "folder/photo.jpg".into(),
            problem: Problem::NotRead(ReadError::NotPdf),
        };
        assert_eq!(
            French.notice(&notice),
            "Attention, photo.jpg : ce n'est pas un PDF."
        );
        assert_eq!(
            English.notice(&notice),
            "Warning, photo.jpg: this is not a PDF file."
        );

        let notice = Notice::MissingVouchers {
            group: Group::Order("ABC123".into()),
            absent: vec![2, 3],
            total: 3,
        };
        assert_eq!(
            French.notice(&notice),
            "Attention, commande ABC123 : il manque les bons 2, 3 sur 3."
        );
        assert_eq!(
            English.notice(&notice),
            "Warning, order ABC123: vouchers 2, 3 of 3 are missing."
        );

        let notice = Notice::MissingVouchers {
            group: Group::File("folder/a.pdf".into()),
            absent: vec![2],
            total: 3,
        };
        assert_eq!(
            French.notice(&notice),
            "Attention, a.pdf (sans numéro de commande) : il manque le bon 2 sur 3."
        );
        assert_eq!(
            English.notice(&notice),
            "Warning, a.pdf (no order number): voucher 2 of 3 is missing."
        );
    }
}
