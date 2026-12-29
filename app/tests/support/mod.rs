use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{
    ExternalPaths, FileDropEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, ScrollSource,
    TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use image::{Rgb, RgbImage};
use magpie::{APP, Location, Watch, open};
use rookery::store::{Author, ItemId, Library};
use serde_json::Value;
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_STOPS: usize = 40;

pub struct Fixture {
    temp_dir: TempDir,
}

impl Fixture {
    pub fn empty() -> Self {
        Self {
            temp_dir: tempfile::tempdir().expect("the temporary folder accepts writes"),
        }
    }

    pub fn with_photos(names: &[&str]) -> (Self, Vec<ItemId>) {
        let fixture = Self::empty();
        fixture.location().create().expect("the folder is new");
        let items = names
            .iter()
            .map(|name| fixture.add(&fixture.photo(name)))
            .collect();
        (fixture, items)
    }

    pub fn location(&self) -> Location {
        Location::temporary(self.temp_dir.path())
    }

    pub fn folder(&self) -> &Path {
        self.temp_dir.path()
    }

    pub fn library(&self) -> Library {
        let folder = self
            .location()
            .known_path()
            .expect("the library was created");
        Library::open(folder, Author::terminal(APP)).expect("the library opens")
    }

    pub fn use_on_page(&self, page: &str, items: &[ItemId]) {
        let folder = self
            .location()
            .known_path()
            .expect("the library was created");
        Library::open(folder, Author::screen("notebook"))
            .and_then(|mut notebook| notebook.set_usages(page, items))
            .expect("the other app reports the use");
    }

    pub fn add(&self, file: &Path) -> ItemId {
        self.library().add(file).expect("the file is added").item()
    }

    pub fn lose_database(&self) {
        let folder = self
            .location()
            .known_path()
            .expect("the library was created");
        for name in ["rookery.db", "rookery.db-shm", "rookery.db-wal"] {
            let _not_every_database_has_a_journal = std::fs::remove_file(folder.join(name));
        }
    }

    pub fn photo(&self, name: &str) -> PathBuf {
        let shade = name.bytes().fold(0_u8, u8::wrapping_add);
        let path = self.temp_dir.path().join(format!("{name}.png"));
        RgbImage::from_pixel(64, 48, Rgb([shade, 95, 138]))
            .save(&path)
            .expect("the temporary folder accepts writes");
        path
    }

    pub fn texts(&self, count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|number| {
                let path = self.temp_dir.path().join(format!("{number}.txt"));
                std::fs::write(&path, number.to_string())
                    .expect("the temporary folder accepts writes");
                path
            })
            .collect()
    }

    pub fn open(&self, cx: &mut TestAppContext) -> Harness {
        cx.executor().allow_parking();
        cx.update(|cx| open(self.location(), Watch::Off, cx));
        Harness::new(cx)
    }
}

fn labels_in(tree: &Value, role: &str) -> Vec<String> {
    fields_in(tree, role, "label")
}

fn fields_in(tree: &Value, role: &str, field: &str) -> Vec<String> {
    tree["nodes"]
        .as_object()
        .into_iter()
        .flat_map(|nodes| nodes.values())
        .map(|node| &node["aria"])
        .filter(|aria| aria["role"] == role)
        .filter_map(|aria| aria[field].as_str().map(str::to_owned))
        .collect()
}

fn highlighted_label(tree: &Value) -> Option<String> {
    let highlighted = tree["active_descendant_focus"].as_str()?;
    let name = tree["nodes"][highlighted]["aria"]["label"].as_str()?;
    Some(name.to_owned())
}

fn focused_label(tree: &Value) -> Option<String> {
    let focus = tree["gpui_focus"].as_str()?;
    let name = tree["nodes"][focus]["aria"]["label"].as_str()?;
    Some(name.to_owned())
}

pub struct Harness {
    pub cx: VisualTestContext,
}

impl Harness {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.run_until_parked();
        let newest = *cx.windows().last().expect("a window has just opened");
        let mut cx = VisualTestContext::from_window(newest, cx);
        cx.update(|window, _| window.activate_window());
        cx.simulate_accessibility_activation();
        Self { cx }
    }

    fn tree(&mut self) -> Value {
        self.cx.run_until_parked();
        self.current_tree()
    }

    fn current_tree(&mut self) -> Value {
        let written = self
            .cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("the screen reader is on");
        serde_json::from_str(&written).expect("GPUI writes JSON")
    }

    pub fn names(&mut self, role: &str) -> Vec<String> {
        labels_in(&self.tree(), role)
    }

    pub fn current_names(&mut self, role: &str) -> Vec<String> {
        labels_in(&self.current_tree(), role)
    }

    pub fn current_descriptions(&mut self, role: &str) -> Vec<String> {
        fields_in(&self.current_tree(), role, "description")
    }

    pub fn texts(&mut self) -> Vec<String> {
        fields_in(&self.tree(), "Label", "value")
    }

    pub fn value(&mut self, role: &str, name: &str) -> Option<String> {
        self.tree()["nodes"]
            .as_object()?
            .values()
            .map(|node| &node["aria"])
            .find(|aria| aria["role"] == role && aria["label"] == name)
            .and_then(|aria| aria["value"].as_str().map(str::to_owned))
    }

    pub fn descriptions(&mut self, role: &str) -> Vec<String> {
        fields_in(&self.tree(), role, "description")
    }

    pub fn shortcuts(&mut self, role: &str) -> Vec<String> {
        fields_in(&self.tree(), role, "keyboard_shortcut")
    }

    pub fn items(&mut self) -> Vec<String> {
        let mut names = self.names("ListBoxOption");
        names.sort();
        names
    }

    pub fn selected(&mut self) -> Vec<String> {
        self.tree()["nodes"]
            .as_object()
            .into_iter()
            .flat_map(|nodes| nodes.values())
            .map(|node| &node["aria"])
            .filter(|aria| aria["role"] == "ListBoxOption" && aria["selected"] == true)
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    pub fn scroll_down(&mut self, position: Point<Pixels>, distance: Pixels) {
        let scroll = ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.0), -distance)),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        };
        self.cx.update(|window, cx| {
            window.dispatch_event(PlatformInput::Scroll(scroll), cx);
        });
        self.cx.run_until_parked();
    }

    pub fn chosen_option(&mut self) -> Option<String> {
        self.tree()["nodes"]
            .as_object()?
            .values()
            .map(|node| &node["aria"])
            .find(|aria| aria["role"] == "RadioButton" && aria["toggled"] == "True")
            .and_then(|aria| aria["label"].as_str().map(str::to_owned))
    }

    pub fn focused(&mut self) -> Option<String> {
        focused_label(&self.tree())
    }

    pub fn run_until_shown(&mut self, role: &str, name: &str) {
        while !labels_in(&self.current_tree(), role).contains(&name.to_owned()) {
            assert!(
                self.cx.executor().tick(),
                "nothing else moves before {name}"
            );
        }
    }

    pub fn tab_to_without_running(&mut self, name: &str) {
        let mut stops = 0;
        while focused_label(&self.current_tree()).as_deref() != Some(name) {
            stops += 1;
            assert!(stops < MAX_STOPS, "Tab did not reach {name}");
            self.press_without_running("tab");
        }
    }

    pub fn press_without_running(&mut self, key: &'static str) {
        let key = Keystroke::parse(key).expect("the key exists");
        self.cx.update(|window, cx| {
            window.dispatch_keystroke(key.clone(), cx);
            let release = PlatformInput::KeyUp(KeyUpEvent { keystroke: key });
            window.dispatch_event(release, cx);
        });
    }

    pub fn tab_to(&mut self, name: &str) {
        let mut stops = 0;
        while self.focused().as_deref() != Some(name) {
            stops += 1;
            assert!(stops < MAX_STOPS, "Tab did not reach {name}");
            self.press("tab");
        }
    }

    pub fn activate(&mut self, name: &str) {
        self.tab_to(name);
        self.press("enter");
    }

    pub fn activate_in_dialog(&mut self, name: &str) {
        self.tab_to("Cancel");
        self.press("tab");
        assert_eq!(self.focused().as_deref(), Some(name));
        self.press("enter");
    }

    pub fn choose_in_menu(&mut self, name: &str) {
        self.arrow_to_in_menu(name);
        self.press("enter");
    }

    pub fn arrow_to_in_menu(&mut self, name: &str) {
        self.wait_for_name("MenuItem", name);
        self.press("home");
        let mut stops = 0;
        while highlighted_label(&self.tree()).as_deref() != Some(name) {
            stops += 1;
            assert!(stops < MAX_STOPS, "the arrows did not reach {name}");
            self.press("down");
        }
    }

    pub fn answer_path_prompt(&mut self, paths: Option<Vec<PathBuf>>) {
        self.cx.simulate_path_prompt_response(|_| paths);
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, button: MouseButton, position: Point<Pixels>) {
        let no_modifiers = Modifiers::default();
        self.cx.simulate_mouse_move(position, None, no_modifiers);
        self.cx.simulate_mouse_down(position, button, no_modifiers);
        self.cx.simulate_mouse_up(position, button, no_modifiers);
    }

    pub fn double_click(&mut self, position: Point<Pixels>) {
        for click_count in [1, 2] {
            self.cx.simulate_event(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count,
            });
        }
    }

    pub fn press_down(&mut self, position: Point<Pixels>) {
        let no_modifiers = Modifiers::default();
        self.cx.simulate_mouse_move(position, None, no_modifiers);
        self.cx
            .simulate_mouse_down(position, MouseButton::Left, no_modifiers);
    }

    pub fn drag_to(&mut self, position: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(position, MouseButton::Left, Modifiers::default());
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    pub fn release_at(&mut self, position: Point<Pixels>) {
        self.release_with(position, Modifiers::default());
    }

    pub fn release_with(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.cx
            .simulate_mouse_up(position, MouseButton::Left, modifiers);
    }

    pub fn drop_files(&mut self, position: Point<Pixels>, paths: &[PathBuf]) {
        self.hover_files(position, paths);
        self.cx.simulate_event(FileDropEvent::Submit { position });
    }

    pub fn hover_files(&mut self, position: Point<Pixels>, paths: &[PathBuf]) {
        self.cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths.iter().cloned().collect()),
        });
    }

    pub fn press(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).expect("the key exists"),
        });
    }

    pub fn wait_for(&mut self, what: &str, ready: impl Fn(&mut Self) -> bool) {
        let end = Instant::now() + TIMEOUT;
        while !ready(self) {
            assert!(Instant::now() < end, "took too long: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.update(|window, _| window.refresh());
        }
    }

    pub fn wait_for_items(&mut self, names: &[&str]) {
        self.wait_for(&format!("{names:?}"), |harness| harness.items() == names);
    }

    pub fn wait_for_start(&mut self, role: &str, start: &str) {
        self.wait_for(start, |harness| {
            harness
                .names(role)
                .iter()
                .any(|written| written.starts_with(start))
        });
    }

    pub fn wait_for_name(&mut self, role: &str, name: &str) {
        self.wait_for(name, |harness| {
            harness.names(role).iter().any(|written| written == name)
        });
    }
}
