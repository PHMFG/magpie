#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use gpui::TestAppContext;
use rookery::store::Error;
use support::Fixture;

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
