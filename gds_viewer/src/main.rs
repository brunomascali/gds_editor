pub mod app;
pub mod camera;
pub mod lyp;
pub mod scene;

use std::{path::PathBuf, process::ExitCode};

use gdsii::parser::GDSIIParser;

#[derive(clap::Parser)]
#[command(version, about)]
struct Args {
    file: Option<PathBuf>,
    /// KLayout layer properties file (.lyp) with layer names and colors
    #[arg(long, value_name = "FILE")]
    lyp: Option<PathBuf>,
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
        // Fixed app name: it also names the folder where eframe stores data
        // (recent files), so it must not change from run to run.
        "gds_viewer",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_maximized(true)
                .with_title(title),
            // Keep opening maximized instead of restoring the last window size.
            persist_window: false,
            ..Default::default()
        },
        Box::new(move |cc| {
            // Labels act like UI text, not documents: no text selection or I-beam cursor.
            cc.egui_ctx
                .all_styles_mut(|style| style.interaction.selectable_labels = false);
            app::install_fonts(&cc.egui_ctx);
            let recent = cc
                .storage
                .and_then(|s| eframe::get_value(s, app::RecentFiles::STORAGE_KEY))
                .unwrap_or_default();
            let mut app = app::App::new(initial, recent);
            // --lyp, or else the .lyp loaded last time.
            let lyp = args.lyp.or_else(|| {
                cc.storage
                    .and_then(|s| eframe::get_value::<Option<PathBuf>>(s, app::LYP_STORAGE_KEY))
                    .flatten()
            });
            if let Some(path) = lyp {
                app.load_layer_properties(&path);
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
