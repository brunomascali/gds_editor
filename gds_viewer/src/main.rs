pub mod app;
pub mod camera;
pub mod scene;

use std::{path::PathBuf, process::ExitCode};

use gdsii::gds::GDSIIParser;

#[derive(clap::Parser)]
#[command(version, about)]
struct Args {
    file: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = <Args as clap::Parser>::parse();

    let initial = match &args.file {
        None => None,
        Some(path) => match GDSIIParser::parse(path) {
            Ok(gdsii) => Some((gdsii, path.display().to_string())),
            Err(e) => {
                eprintln!("error: cannot read {}: {e}", path.display());
                None
            }
        },
    };

    let title = match &initial {
        Some((_, name)) => format!("GDS viewer — {name}"),
        None => "GDS viewer".to_string(),
    };
    let result = eframe::run_native(
        &title,
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            // Labels act like UI text, not documents: no text selection or I-beam cursor.
            cc.egui_ctx
                .all_styles_mut(|style| style.interaction.selectable_labels = false);
            app::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app::App::new(initial)))
        }),
    );
    if let Err(e) = result {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
