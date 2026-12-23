// No console window behind the program.
#![windows_subsystem = "windows"]

mod app;

use std::env;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui::ViewportBuilder;
use steam_voucher_helper::language::Language;
use steam_voucher_helper::reader::hide_panic_messages;

const NAME: &str = "Steam Voucher Helper";

fn main() -> ExitCode {
    hide_panic_messages();
    let language = Language::current();

    // Windows passes files dropped on the program's icon as arguments.
    let files: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the icon is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([460.0, 540.0])
            .with_min_inner_size([400.0, 360.0])
            .with_icon(icon),
        ..Default::default()
    };
    let run = || {
        eframe::run_native(
            NAME,
            options,
            Box::new(|_| Ok(Box::new(app::App::new(language, files)))),
        )
    };

    // There is no console to print to: without a message, a double click on a
    // computer that lacks OpenGL would seem to do nothing. The window library
    // returns an error in some cases, and panics in others.
    let message = match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(())) => return ExitCode::SUCCESS,
        Ok(Err(error)) => language.window_failed(&error.to_string()),
        Err(_) => language.window_stopped().to_owned(),
    };
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(NAME)
        .set_description(message)
        .show();
    ExitCode::FAILURE
}
