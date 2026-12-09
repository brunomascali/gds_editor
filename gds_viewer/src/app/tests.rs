use std::{
    path::Path,
    sync::Arc,
};

use egui::{Color32, Id};
use gdsii::gds::GDSII;

use super::{App, RecentFiles, document::{Document, fill_from}, load, tabs::Tab};
use crate::{lyp::LayerPalette, scene::LayerKey};

fn app_with_tabs(names: &[&str]) -> App {
    let mut app = App::new(None, RecentFiles::default());
    for name in names {
        app.add_tab(GDSII::new(), name.to_string());
    }
    app
}

fn names(app: &App) -> Vec<&str> {
    app.tabs.iter().map(|t| t.doc().unwrap().file_name.as_str()).collect()
}

#[test]
fn closing_tabs_keeps_a_sensible_active_tab() {
    let ctx = egui::Context::default();
    let mut app = app_with_tabs(&["a", "b", "c", "d"]);
    assert_eq!(app.active, 3, "a new tab becomes active");

    app.active = 2; // "c"
    app.close_tab(0, &ctx); // close a tab before the active one
    assert_eq!(names(&app), ["b", "c", "d"]);
    assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "c", "still showing c");

    app.close_tab(app.active, &ctx); // close the active tab: its right neighbour
    assert_eq!(names(&app), ["b", "d"]);
    assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "d");

    app.close_tab(app.active, &ctx); // close the last tab while active
    assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "b");

    app.close_tab(7, &ctx); // out of range: ignored
    app.close_tab(0, &ctx);
    assert!(app.tabs.is_empty());
    app.close_tab(0, &ctx); // nothing open: no panic
}

#[test]
fn close_all_tabs_frees_every_document() {
    let ctx = egui::Context::default();
    let mut app = app_with_tabs(&["a", "b", "c"]);
    let ids: Vec<Id> = app.tabs.iter().map(|t| t.id().with("state")).collect();
    for (tab, &id) in app.tabs.iter_mut().zip(&ids) {
        let Tab::Doc(doc) = tab else { unreachable!() };
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, id, false);
        state.set_open(true);
        state.store(&ctx);
        doc.ui_state_ids.insert(id);
    }

    app.close_all_tabs(&ctx);
    assert!(app.tabs.is_empty());
    assert_eq!(app.active, 0);
    assert!(ids.iter().all(|&id| egui::collapsing_header::CollapsingState::load(&ctx, id).is_none()));

    app.close_all_tabs(&ctx); // nothing open: no panic
    app.add_tab(GDSII::new(), "d".into());
    assert_eq!((app.tabs.len(), app.active), (1, 0));
}

#[test]
fn tab_ids_are_unique_and_never_reused() {
    let ctx = egui::Context::default();
    let mut app = app_with_tabs(&["a", "b"]);
    let first = app.tabs[0].id();
    app.close_tab(0, &ctx);
    app.add_tab(GDSII::new(), "c".into());
    assert!(app.tabs.iter().all(|t| t.id() != first));
    assert_ne!(app.tabs[0].id(), app.tabs[1].id());
}

#[test]
fn closing_a_tab_removes_its_egui_state() {
    let ctx = egui::Context::default();
    let mut app = app_with_tabs(&["a", "b"]);

    // Simulate widget state both tabs stored while shown.
    let mut ids = vec![];
    for tab in &mut app.tabs {
        let Tab::Doc(doc) = tab else { unreachable!() };
        let id = doc.id.with("some layer");
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
            &ctx, id, false,
        );
        state.set_open(true);
        state.store(&ctx);
        ctx.data_mut(|d| d.insert_persisted(id, egui::scroll_area::State::default()));
        doc.ui_state_ids.insert(id);
        ids.push(id);
    }

    app.close_tab(0, &ctx);

    let has_state = |id| {
        egui::collapsing_header::CollapsingState::load(&ctx, id).is_some()
            || ctx.data_mut(|d| d.get_persisted::<egui::scroll_area::State>(id).is_some())
    };
    assert!(!has_state(ids[0]), "closed tab's state is gone");
    assert!(has_state(ids[1]), "other tab's state is untouched");
}

#[test]
fn recent_files_survive_save_and_load() {
    #[derive(Default)]
    struct MemoryStorage(std::collections::HashMap<String, String>);
    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    let mut app = App::new(None, RecentFiles::default());
    app.recent.add(Path::new("first.gds"));
    app.recent.add(Path::new("second.gds"));
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);

    let loaded: RecentFiles = eframe::get_value(&storage, RecentFiles::STORAGE_KEY).unwrap();
    assert_eq!(loaded, app.recent);
    // nothing stored yet (first run): empty list, as main() does
    let empty: RecentFiles =
        eframe::get_value(&MemoryStorage::default(), RecentFiles::STORAGE_KEY).unwrap_or_default();
    assert!(empty.paths().is_empty());
}

#[test]
fn opening_a_file_adds_it_to_recent() {
    let mut app = App::new(None, RecentFiles::default());
    app.open(Path::new("testdata/AND2_X1.gds"));
    assert_eq!(app.tabs.len(), 1, "{:?}", app.error);
    assert!(app.recent.paths()[0].ends_with("testdata/AND2_X1.gds"));

    // a recent file that no longer exists is dropped when opening it fails
    app.recent.add(Path::new("gone.gds"));
    app.open(Path::new("gone.gds"));
    assert!(app.error.is_some());
    assert!(!app.recent.paths().iter().any(|p| p.ends_with("gone.gds")));
}

#[test]
fn an_open_file_is_not_opened_again() {
    let mut app = App::new(None, RecentFiles::default());
    app.open(Path::new("testdata/AND2_X1.gds"));
    app.open(Path::new("testdata/AND2_X2.gds"));
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active, 1);

    // same file again, also through a different relative path: no new
    // tab, its existing tab becomes active
    app.open(Path::new("testdata/AND2_X1.gds"));
    app.open(Path::new("./testdata/../testdata/AND2_X1.gds"));
    assert_eq!(app.tabs.len(), 2, "{:?}", app.error);
    assert_eq!(app.active, 0);
    assert!(app.error.is_none());

    // once closed, it can be opened again
    let ctx = egui::Context::default();
    app.close_tab(0, &ctx);
    app.open(Path::new("testdata/AND2_X1.gds"));
    assert_eq!(app.tabs.len(), 2);
}

#[test]
fn opening_several_files_gives_one_tab_each() {
    let mut app = App::new(None, RecentFiles::default());
    app.open_all(vec![
        "testdata/AND2_X1.gds".into(),
        "testdata/AND2_X2.gds".into(),
        "testdata/AND2_X1.gds".into(), // picked twice: still one tab
        "missing-1.gds".into(),
        "testdata/AND3_X1.gds".into(),
        "missing-2.gds".into(),
    ]);
    let names: Vec<_> = app.tabs.iter().map(|t| t.label().0).collect();
    assert_eq!(names, ["AND2_X1.gds", "AND2_X2.gds", "AND3_X1.gds"]);
    assert_eq!(app.active, 2, "the last opened file is shown");

    // both failures are reported together, not just the last one
    let error = app.error.as_deref().unwrap();
    assert!(error.contains("missing-1.gds") && error.contains("missing-2.gds"), "{error}");
}

#[test]
fn new_tab_shows_start_screen_and_is_filled_by_the_next_open() {
    let mut app = App::new(None, RecentFiles::default());
    app.open(Path::new("testdata/AND2_X1.gds"));
    app.new_tab();
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active, 1);
    assert!(matches!(app.tabs[1], Tab::Start { .. }));
    assert_eq!(app.tabs[1].label().0, "New Tab");

    // opening several files from the empty tab: the first fills it,
    // the rest get tabs of their own
    app.open_all(vec!["testdata/AND2_X2.gds".into(), "testdata/AND3_X1.gds".into()]);
    let labels: Vec<_> = app.tabs.iter().map(|t| t.label().0).collect();
    assert_eq!(labels, ["AND2_X1.gds", "AND2_X2.gds", "AND3_X1.gds"]);
    assert_eq!(app.active, 2);

    // a file already open from an empty tab: switch to it, keep the empty tab
    app.new_tab();
    app.open(Path::new("testdata/AND2_X1.gds"));
    assert_eq!(app.active, 0);
    assert!(matches!(app.tabs[3], Tab::Start { .. }));

    // empty tabs close like any other
    let ctx = egui::Context::default();
    app.close_tab(3, &ctx);
    assert_eq!(app.tabs.len(), 3);
    assert!(app.tabs.iter().all(|t| t.doc().is_some()));
}

#[test]
fn empty_tab_ids_are_unique_too() {
    let mut app = App::new(None, RecentFiles::default());
    app.new_tab();
    app.new_tab();
    app.add_tab(GDSII::new(), "a".into()); // fills the active empty tab
    assert_eq!(app.tabs.len(), 2);
    assert_ne!(app.tabs[0].id(), app.tabs[1].id());
}

#[test]
fn ctrl_tab_cycles_through_tabs_and_wraps() {
    let mut app = App::new(None, RecentFiles::default());
    app.cycle_tab(1); // no tabs: nothing happens
    assert_eq!(app.active, 0);

    let mut app = app_with_tabs(&["a", "b", "c"]);
    app.active = 0;
    app.cycle_tab(1);
    assert_eq!(app.active, 1);
    app.cycle_tab(1);
    app.cycle_tab(1); // past the last: back to the first
    assert_eq!(app.active, 0);
    app.cycle_tab(-1); // before the first: the last
    assert_eq!(app.active, 2);
}

fn doc(app: &App, index: usize) -> &Document {
    app.tabs[index].doc().unwrap()
}

#[test]
fn lyp_palette_recolors_open_and_new_tabs() {
    let mut app = App::new(None, RecentFiles::default());
    app.open(Path::new("testdata/AND2_X1.gds"));
    let keys: Vec<LayerKey> = doc(&app, 0).styles.keys().copied().collect();
    assert!(keys.len() >= 2, "{keys:?}");
    let (named, other) = (keys[0], keys[1]);
    let builtin_other = doc(&app, 0).styles[&other].outline;

    let lyp = format!(
        r#"<layer-properties><properties>
             <frame-color>#ff0000</frame-color><fill-color>#00ff00</fill-color>
             <visible>false</visible><name>metal9</name>
             <source>{}/{}@1</source>
           </properties></layer-properties>"#,
        named.layer, named.datatype
    );
    app.set_palette(Some(Arc::new(LayerPalette::parse(&lyp).unwrap())));

    let check = |d: &Document| {
        let s = &d.styles[&named];
        assert_eq!(s.name.as_deref(), Some("metal9"));
        assert_eq!(s.outline, Color32::from_rgb(255, 0, 0));
        assert_eq!(s.fill, fill_from(Color32::from_rgb(0, 255, 0)));
        assert!(!s.visible);
        // layers the file doesn't list keep the built-in colors
        assert_eq!(d.styles[&other].outline, builtin_other);
        assert_eq!(d.styles[&other].name, None);
    };
    check(doc(&app, 0));
    assert!(doc(&app, 0).layer_text(named).starts_with("metal9 ("));

    app.open(Path::new("testdata/AND2_X2.gds")); // opened after loading
    check(doc(&app, 1));

    // a bad file reports an error and keeps the loaded colors
    app.load_layer_properties(Path::new("missing.lyp"));
    assert!(app.error.as_deref().unwrap().contains("missing.lyp"));
    check(doc(&app, 0));

    app.set_palette(None);
    for i in 0..2 {
        let s = &doc(&app, i).styles[&named];
        assert_eq!(s.name, None);
        assert!(s.visible);
        assert_ne!(s.outline, Color32::from_rgb(255, 0, 0));
    }
}

#[test]
fn load_reports_errors_instead_of_panicking() {
    assert!(load(Path::new("testdata/inv.gds")).is_ok());
    assert!(load(Path::new("does-not-exist.gds")).is_err());

    // garbage bytes make the parser panic; load must turn that into Err
    let junk = std::env::temp_dir().join("gds_viewer_junk_test.gds");
    std::fs::write(&junk, [0x00, 0x08, 0xFF, 0xFF, 1, 2, 3, 4]).unwrap();
    let result = load(&junk);
    std::fs::remove_file(&junk).ok();
    assert!(result.is_err(), "junk file should not load");
}
