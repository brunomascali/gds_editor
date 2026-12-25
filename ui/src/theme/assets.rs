use std::{borrow::Cow, sync::Arc};

use gpui_kit::{
    App, AssetSource, FontFeatures, Result, SharedString,
    assets::{Assets, icon_assets},
};

icon_assets!(
    ToolbarIcons,
    [
        MousePointer2,
        Move,
        VectorPolygon,
        SquaresUnite,
        Eraser,
        Ruler,
        Trash,
        Save,
        Highlighter,
        Copy,
        RotateCw,
        FlipHorizontal2,
        FlipVertical2,
        Layers,
        Redo2,
        Type,
        Waypoints,
        X
    ]
);

pub const FONT: &str = "Inter";
const FONT_FILES: [&[u8]; 2] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
];

pub fn load_fonts(cx: &App) {
    let fonts = FONT_FILES.map(Cow::Borrowed).to_vec();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("Could not load the {FONT} font: {error}");
    }
}

pub fn equal_width_digits() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ToolbarIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ToolbarIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::assets::IconName;

    #[test]
    fn every_icon_used_by_the_app_is_bundled() {
        for icon in [
            IconName::MousePointer2,
            IconName::Move,
            IconName::VectorPolygon,
            IconName::SquaresUnite,
            IconName::Eraser,
            IconName::Ruler,
            IconName::Redo2,
            IconName::Type,
            IconName::Waypoints,
            IconName::Trash,
            IconName::Play,
            IconName::Undo2,
            IconName::Save,
            IconName::Eye,
            IconName::EyeOff,
            IconName::Highlighter,
            IconName::Copy,
            IconName::RotateCw,
            IconName::FlipHorizontal2,
            IconName::FlipVertical2,
            IconName::Layers,
            IconName::ChevronRight,
            IconName::ChevronDown,
            IconName::Plus,
            IconName::X,
        ] {
            let path = icon.path();
            assert!(AppAssets.load(&path).unwrap().is_some(), "missing {path}");
        }
    }
}
