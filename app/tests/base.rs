#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{TestAppContext, point, px};
use rookery::store::Error;
use support::Fixture;

const OLD_FORMAT: &str =
    "CREATE TABLE versao (atual INTEGER, minima INTEGER); INSERT INTO versao VALUES (3, 2);";

fn make_test_version_library(folder: &Path) {
    std::fs::remove_dir_all(folder).expect("the temporary folder accepts writes");
    std::fs::create_dir_all(folder.join("originais")).expect("the folder is new");
    std::fs::write(folder.join("originais/notes.txt"), "kept").expect("the folder accepts writes");
    let written = Command::new("/usr/bin/sqlite3")
        .arg(folder.join("rookery.db"))
        .arg(OLD_FORMAT)
        .status()
        .expect("sqlite3 comes with macOS");
    assert!(written.success());
}

fn contents_of(folder: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut contents = BTreeMap::new();
    for entry in std::fs::read_dir(folder).expect("the folder can be read") {
        let path = entry.expect("the folder can be read").path();
        if path.is_dir() {
            contents.extend(contents_of(&path));
            contents.insert(path, None);
        } else {
            let bytes = std::fs::read(&path).expect("the file can be read");
            contents.insert(path, Some(bytes));
        }
    }
    contents
}

#[gpui::test]
fn a_library_from_a_test_version_is_refused_and_left_as_it_was(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("the library was created");
    make_test_version_library(&folder);
    let before = contents_of(&folder);
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Find the library");
    let error = Error::MadeByTestVersion;
    let texts = harness.texts();
    assert!(texts.contains(&error.what_happened()), "{texts:?}");
    assert!(texts.contains(&error.next_step().to_owned()), "{texts:?}");
    assert!(!harness.names("Button").contains(&"Choose files".to_owned()));
    harness.drop_files(point(px(600.0), px(400.0)), &[fixture.photo("jay")]);
    harness.wait_for_name("Alert", "Open a library before adding files.");
    assert!(matches!(
        fixture.location().create(),
        Err(Error::MadeByTestVersion)
    ));
    assert_eq!(contents_of(&folder), before);
}

#[gpui::test]
fn choosing_files_on_the_first_run_screen_creates_the_library_with_them(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let magpie_photo = fixture.photo("magpie");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Choose files");
    harness.activate("Choose files");
    assert!(fixture.location().known_path().is_none());
    harness.answer_path_prompt(Some(vec![magpie_photo]));
    harness.wait_for_items(&["magpie"]);
    assert!(fixture.location().known_path().is_some());
}

#[gpui::test]
fn giving_up_choosing_on_the_first_run_screen_creates_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Choose files");
    harness.activate("Choose files");
    harness.answer_path_prompt(None);
    assert!(fixture.location().known_path().is_none());
    harness.wait_for_name("Button", "Choose files");
}

#[gpui::test]
fn the_mosaic_shows_photos_without_the_extension_in_the_name(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    fixture.open(cx).wait_for_items(&["jay", "magpie"]);
}

#[gpui::test]
fn a_file_without_a_preview_also_has_a_name(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let odd_file = fixture.folder().join("recipe.xyz");
    std::fs::write(&odd_file, "salt").expect("the temporary folder accepts writes");
    fixture.add(&odd_file);
    fixture.open(cx).wait_for_items(&["magpie", "recipe"]);
}

#[gpui::test]
fn the_chosen_folder_shows_only_what_is_in_it(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    let mut library = fixture.library();
    let folder = library
        .create_folder("Black", None)
        .expect("the folder is created");
    library
        .add_to_folder(&items[..1], folder)
        .expect("the item goes into the folder");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Black");
    harness.wait_for_items(&["jay"]);
}

#[gpui::test]
fn a_name_changed_by_another_program_shows_up(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    fixture
        .library()
        .rename(items[0], "crow.png")
        .expect("the item is renamed");
    harness.activate("All");
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn a_missing_library_says_what_to_do(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("the library was created");
    std::fs::rename(&folder, fixture.folder().join("elsewhere")).expect("the folder is renamed");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Find the library");
    assert!(!folder.exists());
}

#[gpui::test]
fn try_again_shows_the_photos_when_the_missing_library_is_back(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("the library was created");
    let elsewhere = fixture.folder().join("elsewhere");
    std::fs::rename(&folder, &elsewhere).expect("the folder is renamed");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Try again");
    harness.activate("Try again");
    harness.wait_for_name("Button", "Try again");
    std::fs::rename(&elsewhere, &folder).expect("the folder comes back");
    harness.activate("Try again");
    harness.wait_for_items(&["jay", "magpie"]);
}

#[gpui::test]
fn try_again_shows_the_photos_after_the_library_was_in_use(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("the library was created");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    let other_program = File::create(folder.join("opening.lock")).expect("the file is there");
    other_program.lock().expect("nobody else holds it");
    harness.activate("Inbox");
    harness.wait_for_name("Button", "Find the library");
    assert!(
        harness
            .texts()
            .contains(&Error::LibraryInUse.what_happened())
    );
    drop(other_program);
    harness.activate("Try again");
    harness.wait_for_items(&["jay", "magpie"]);
}

#[gpui::test]
fn a_library_without_its_database_says_what_to_do_and_does_not_start_empty(
    cx: &mut TestAppContext,
) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("the library was created");
    fixture.lose_database();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Find the library");
    let error = Error::LostDatabase {
        path: folder.join("rookery.db"),
    };
    let texts = harness.texts();
    assert!(texts.contains(&error.what_happened()), "{texts:?}");
    assert!(texts.contains(&error.next_step().to_owned()), "{texts:?}");
    assert!(matches!(
        fixture.location().create(),
        Err(Error::LostDatabase { .. })
    ));
    assert!(!folder.join("rookery.db").exists());
}

#[gpui::test]
fn the_selection_stays_when_another_program_changes_the_list(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay", "magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    harness.tab_to("Items");
    harness.press("end");
    assert_eq!(harness.selected(), ["crow"]);
    fixture
        .library()
        .move_to_trash(&items[2..])
        .expect("the item goes to Trash");
    harness.activate("All");
    harness.wait_for_items(&["crow", "jay"]);
    assert_eq!(harness.selected(), ["crow"]);
}

#[gpui::test]
fn a_collapsed_sidebar_can_come_back(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Hide sidebar");
    harness.wait_for_name("Button", "Show sidebar");
    harness.activate("Show sidebar");
    harness.wait_for("the sidebar comes back", |harness| {
        !harness.names("Button").contains(&"Show sidebar".to_owned())
    });
}
