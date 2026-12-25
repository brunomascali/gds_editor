pub mod picker;
pub mod recent;

use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui_kit::{
    App, Entity, KeyBinding, PathPromptOptions, Window, actions,
    component::{WindowExt, notification::Notification},
};

use crate::{canvas::cell_view::CellView, files::picker::Purpose};

actions!(file, [Open, Save, SaveAs]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Open, None),
        KeyBinding::new("ctrl-s", Save, None),
        KeyBinding::new("ctrl-shift-s", SaveAs, None),
    ]);
}

type OnChoose = Rc<dyn Fn(Vec<PathBuf>, &mut Window, &mut App)>;

pub fn choose_files(start: &Path, on_choose: OnChoose, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    let start = start.to_path_buf();
    window
        .spawn(cx, async move |cx| {
            let chosen = chosen.await;
            let _ = cx.update(|window, cx| match chosen {
                Ok(Ok(Some(paths))) => on_choose(paths, window, cx),
                Ok(Err(_)) => pick(Purpose::Open, &start, on_choose, window, cx),
                _ => {}
            });
        })
        .detach();
}

pub fn choose_new_path(current: &Path, on_choose: OnChoose, window: &mut Window, cx: &mut App) {
    let directory = std::path::absolute(current)
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let chosen = cx.prompt_for_new_path(&directory, Some(&file_name(current)));
    let current = current.to_path_buf();
    window
        .spawn(cx, async move |cx| {
            let chosen = chosen.await;
            let _ = cx.update(|window, cx| match chosen {
                Ok(Ok(Some(path))) => on_choose(vec![path], window, cx),
                Ok(Err(_)) => pick(Purpose::Save, &current, on_choose, window, cx),
                _ => {}
            });
        })
        .detach();
}

fn pick(purpose: Purpose, start: &Path, on_choose: OnChoose, window: &mut Window, cx: &mut App) {
    let choose = move |path, window: &mut Window, cx: &mut App| on_choose(vec![path], window, cx);
    picker::show(purpose, start, choose, window, cx);
}

pub fn read_library(path: &Path) -> Result<gds::Library, String> {
    match gds::read_file(path) {
        Ok(library) if library.cells.is_empty() => Err(format!("{} has no cells", path.display())),
        Ok(library) => Ok(library),
        Err(error) => Err(format!("Could not open {}: {error}", path.display())),
    }
}

pub fn save(cell_view: &Entity<CellView>, window: &mut Window, cx: &mut App) {
    let path = cell_view.read(cx).path().to_path_buf();
    save_to(cell_view, path, window, cx);
}

pub fn save_to(cell_view: &Entity<CellView>, path: PathBuf, window: &mut Window, cx: &mut App) {
    let name = file_name(&path);
    let note = match cell_view.update(cx, |view, cx| view.save_to(path.clone(), cx)) {
        Ok(()) => {
            recent::remember(&path);
            Notification::success(format!("Saved {name}"))
        }
        Err(error) => Notification::error(format!("Could not save {name}: {error}")),
    };
    window.push_notification(note, cx);
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub fn is_same_file(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).or_else(|_| std::path::absolute(path));
    a == b || matches!((real(a), real(b)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_gives_a_readable_error() {
        let error = read_library(Path::new("does-not-exist.gds")).unwrap_err();
        assert!(error.starts_with("Could not open does-not-exist.gds"));
    }

    #[test]
    fn a_file_is_the_same_however_its_path_is_written() {
        let path = Path::new("testdata/AND2_X1.gds");
        let absolute = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        assert!(is_same_file(path, &absolute));
        assert!(is_same_file(
            path,
            Path::new("testdata/../testdata/AND2_X1.gds")
        ));
        assert!(!is_same_file(path, Path::new("testdata/heartbeat.gds")));
        assert!(!is_same_file(path, Path::new("new.gds")));
    }
}
