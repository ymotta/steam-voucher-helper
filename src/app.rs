//! The window. It shows a [`Session`] and forwards clicks to it.

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{
    Align, Button, CentralPanel, Color32, Context, Frame, Label, Layout, Margin, Panel, RichText,
    ScrollArea, Stroke, Ui, vec2,
};
use steam_voucher_helper::language::Language;
use steam_voucher_helper::session::{Entry, Session, Status};
use steam_voucher_helper::steam::{ACCOUNT_URL, open_in_browser};

const PRIMARY: Color32 = Color32::from_rgb(30, 100, 190);
const OPENED: Color32 = Color32::from_rgb(70, 150, 90);

pub struct App {
    session: Session,
    language: Language,
    /// Opens an address in the browser; replaced in tests.
    open: Box<dyn FnMut(&str) -> bool>,
    /// Remembers the language chosen; replaced in tests.
    save: Box<dyn FnMut(Language)>,
}

impl App {
    pub fn new(language: Language, files: Vec<PathBuf>) -> Self {
        let mut app = Self {
            session: Session::default(),
            language,
            open: Box::new(open_in_browser),
            // On failure, the language is only forgotten at the next start.
            save: Box::new(|language| drop(language.save())),
        };
        app.add_files(files);
        app
    }

    fn tick(&mut self, ctx: &Context) {
        if let Some(wait) = self.session.tick(Instant::now(), &mut self.open) {
            ctx.request_repaint_after(wait);
        }
    }

    fn add_files(&mut self, files: Vec<PathBuf>) {
        for path in files {
            self.session.load(&path);
        }
    }

    fn choose_files(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files();
        self.add_files(files.unwrap_or_default());
    }

    fn language_choice(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for language in Language::ALL.into_iter().rev() {
                    let label = ui.selectable_label(self.language == language, language.name());
                    if label.clicked() {
                        self.language = language;
                        (self.save)(language);
                    }
                }
            });
        });
        ui.add_space(4.0);
    }

    fn drop_zone(&mut self, ui: &mut Ui) {
        let language = self.language;
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        let visuals = ui.visuals();
        let (fill, stroke) = if hovering {
            (visuals.selection.bg_fill, visuals.selection.stroke)
        } else {
            (
                visuals.faint_bg_color,
                Stroke::new(1.0, visuals.weak_text_color()),
            )
        };
        Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(8)
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(language.drop_here()).size(18.0).strong());
                    ui.label(RichText::new(language.supported()).strong());
                    ui.add_space(6.0);
                    if ui.button(language.choose_files()).clicked() {
                        self.choose_files();
                    }
                });
            });
    }

    fn code_list(&mut self, ui: &mut Ui) {
        let mut clicked = None;
        for (index, entry) in self.session.entries().iter().enumerate() {
            if entry_row(ui, entry, self.language) {
                clicked = Some(index);
            }
            ui.separator();
        }
        if let Some(index) = clicked {
            self.session.open_one(index, &mut self.open);
        }
    }

    fn actions(&mut self, ui: &mut Ui) {
        let language = self.language;
        let has_codes = !self.session.entries().is_empty();
        ui.add_space(8.0);
        if has_codes {
            ui.label(language.account_warning());
            if ui.link(language.check_account()).clicked() {
                (self.open)(ACCOUNT_URL);
            }
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            if let Some(remaining) = self.session.remaining() {
                if ui.button(language.stop()).clicked() {
                    self.session.stop();
                }
                ui.spinner();
                ui.label(language.left_to_open(remaining));
                return;
            }

            let count = self.session.to_open();
            if count > 0 {
                let text = RichText::new(language.redeem(count)).size(16.0);
                let button = Button::new(text.color(Color32::WHITE))
                    .fill(PRIMARY)
                    .min_size(vec2(160.0, 34.0));
                if ui.add(button).clicked() {
                    self.session.start(Instant::now());
                    ui.ctx().request_repaint();
                }
            } else if has_codes && ui.button(language.open_all_again()).clicked() {
                self.session.restart(Instant::now());
                ui.ctx().request_repaint();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(language.clear()).clicked() {
                    self.session.clear();
                }
            });
        });
        ui.add_space(8.0);
    }

    fn show(&mut self, ui: &mut Ui) {
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.add_files(dropped);

        let notices = self.session.notices();
        if !self.session.entries().is_empty() || !notices.is_empty() {
            Panel::bottom("actions").show(ui, |ui| self.actions(ui));
        }
        CentralPanel::default().show(ui, |ui| {
            self.language_choice(ui);
            self.drop_zone(ui);
            ui.add_space(8.0);
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for notice in notices {
                        let color = ui.visuals().warn_fg_color;
                        ui.colored_label(color, self.language.notice(&notice));
                    }
                    ui.add_space(4.0);
                    self.code_list(ui);
                    if self
                        .session
                        .entries()
                        .iter()
                        .any(|e| e.status == Status::Opened)
                    {
                        ui.weak(self.language.opened_means());
                    }
                });
        });
    }
}

impl eframe::App for App {
    /// Runs even while the browser hides the window, unlike `ui`.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Draws one code and returns whether its button was clicked.
fn entry_row(ui: &mut Ui, entry: &Entry, language: Language) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(entry.code.as_str())
                    .monospace()
                    .size(15.0)
                    .strong(),
            );
            ui.set_max_width(230.0);
            ui.add(Label::new(RichText::new(&entry.file).small()).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (button, status) = match entry.status {
                Status::Pending => (language.open(), RichText::new(language.pending()).weak()),
                Status::Opened => (
                    language.open_again(),
                    RichText::new(language.opened()).color(OPENED),
                ),
                Status::Failed => (
                    language.retry(),
                    RichText::new(language.no_browser()).color(ui.visuals().error_fg_color),
                ),
            };
            clicked = ui.button(button).clicked();
            ui.label(status);
        });
    });
    clicked
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;

    use eframe::egui::DroppedFile;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::*;

    type Log = Rc<RefCell<Vec<String>>>;

    /// The real window in French, except that addresses and settings are
    /// recorded instead of opened and saved.
    fn window(pages: &[&str]) -> (Harness<'static, App>, Log) {
        let log = Log::default();
        let (opened, saved) = (Rc::clone(&log), Rc::clone(&log));
        let mut app = App {
            session: Session::default(),
            language: Language::French,
            open: Box::new(move |url| {
                opened.borrow_mut().push(url.to_owned());
                true
            }),
            save: Box::new(move |language| saved.borrow_mut().push(language.tag().to_owned())),
        };
        if !pages.is_empty() {
            let pages = pages.iter().map(|p| Some(p.to_string())).collect();
            app.session.add_file("bons.pdf", Ok(pages));
        }
        let mut harness = Harness::builder()
            .with_size(vec2(460.0, 520.0))
            .build_ui_state(
                |ui, app: &mut App| {
                    app.tick(&ui.ctx().clone());
                    app.show(ui);
                },
                app,
            );
        harness.run_steps(2);
        (harness, log)
    }

    fn click(harness: &mut Harness<'_, App>, label: &str) {
        harness.get_by_label(label).click();
        harness.run_steps(3);
    }

    const TWO_CODES: [&str; 2] = ["AAAAA-AAAAA-AAAA1", "BBBBB-BBBBB-BBBB2"];

    #[test]
    fn showing_codes_opens_nothing() {
        let (harness, opened) = window(&TWO_CODES);
        harness.get_by_label("AAAAA-AAAAA-AAAA1");
        harness.get_by_label("BBBBB-BBBBB-BBBB2");
        harness.get_by_label("Activer 2 codes");
        assert!(opened.borrow().is_empty());
    }

    #[test]
    fn activate_opens_the_first_code_then_can_be_stopped() {
        let (mut harness, opened) = window(&TWO_CODES);
        click(&mut harness, "Activer 2 codes");
        assert_eq!(
            *opened.borrow(),
            ["https://store.steampowered.com/account/redeemwalletcode?code=AAAAA-AAAAA-AAAA1"]
        );
        harness.get_by_label("ouvert");
        click(&mut harness, "Arrêter");
        harness.get_by_label("Activer 1 code");
        assert_eq!(opened.borrow().len(), 1);
    }

    #[test]
    fn a_row_button_opens_only_its_code() {
        let (mut harness, opened) = window(&TWO_CODES[..1]);
        click(&mut harness, "Ouvrir");
        harness.get_by_label("Rouvrir");
        assert_eq!(opened.borrow().len(), 1);
    }

    #[test]
    fn everything_can_be_opened_again() {
        let (mut harness, opened) = window(&TWO_CODES[..1]);
        assert!(harness.query_by_label("Tout rouvrir").is_none());
        click(&mut harness, "Activer 1 code");
        assert!(harness.query_by_label("Activer 1 code").is_none());
        click(&mut harness, "Tout rouvrir");
        assert_eq!(opened.borrow().len(), 2);
    }

    #[test]
    fn account_link_opens_the_account_page() {
        let (mut harness, opened) = window(&TWO_CODES);
        click(&mut harness, "Vérifier le compte connecté");
        assert_eq!(*opened.borrow(), [ACCOUNT_URL]);
    }

    #[test]
    fn the_language_can_be_changed_and_is_remembered() {
        let (mut harness, log) = window(&["AAAAA-AAAAA-AAAA1 Bon 1/2"]);
        harness.get_by_label_contains("il manque le bon 2 sur 2");
        click(&mut harness, "English");
        harness.get_by_label("Redeem 1 code");
        harness.get_by_label_contains("voucher 2 of 2 is missing");
        assert_eq!(*log.borrow(), ["en"]);
        click(&mut harness, "Français");
        harness.get_by_label("Activer 1 code");
        assert_eq!(*log.borrow(), ["en", "fr"]);
    }

    #[test]
    fn clear_empties_the_window() {
        let (mut harness, _) = window(&TWO_CODES);
        click(&mut harness, "Vider la liste");
        assert!(harness.query_by_label("AAAAA-AAAAA-AAAA1").is_none());
        assert!(harness.query_by_label("Vider la liste").is_none());
    }

    #[test]
    fn dropped_files_are_read() {
        #[derive(Debug)]
        struct Dropped;
        impl DroppedFile for Dropped {
            fn path(&self) -> &Path {
                Path::new("folder/missing.pdf")
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                Err("unused".into())
            }
        }
        let (mut harness, _) = window(&[]);
        harness.input_mut().dropped_files.push(Arc::new(Dropped));
        harness.run_steps(2);
        let notice = "Attention, missing.pdf : fichier illisible (abîmé ou protégé).";
        harness.get_by_label(notice);

        // Nothing to activate, but the notice can be cleared.
        assert!(harness.query_by_label("Tout rouvrir").is_none());
        click(&mut harness, "Vider la liste");
        assert!(harness.query_by_label(notice).is_none());
    }
}
