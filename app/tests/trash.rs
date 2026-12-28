#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use gpui::{MouseButton, Pixels, Point, TestAppContext, point, px};
use rookery::store::Rating;
use support::{Fixture, Harness};

const FIRST_PHOTO: Point<Pixels> = point(px(260.0), px(110.0));
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const SIDEBAR_TRASH: Point<Pixels> = point(px(60.0), px(230.0));

fn select_first(harness: &mut Harness) {
    harness.tab_to("Items");
    harness.press("home");
}

#[gpui::test]
fn delete_moves_to_trash_and_undo_puts_back_with_everything(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    let mut library = fixture.library();
    let folder = library
        .create_folder("Black", None)
        .expect("the folder is created");
    library
        .add_to_folder(&items, folder)
        .and_then(|()| library.add_tags(&items, &["bird"]))
        .and_then(|()| library.set_note(items[1], "on the wire"))
        .expect("the data is written");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    assert_eq!(harness.selected(), ["magpie"]);
    harness.press("backspace");
    harness.wait_for_items(&["jay"]);
    harness.wait_for_name("Status", "1 item in Trash.");
    library
        .set_rating(&items[..1], Rating::MAX)
        .expect("another change happens in the middle");
    harness.activate("Undo");
    harness.wait_for_items(&["jay", "magpie"]);
    let reader = library.reader().expect("the library opens");
    let details = reader.details(items[1]).expect("the item came back");
    assert_eq!(details.folders, [folder]);
    assert_eq!(details.tags, ["bird"]);
    assert_eq!(details.note, "on the wire");
}

#[gpui::test]
fn undo_restores_the_rest_when_an_item_already_returned(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay", "magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    select_first(&mut harness);
    harness.press("shift-right");
    harness.press("backspace");
    harness.wait_for_name("Status", "2 items in Trash.");
    fixture
        .library()
        .restore_from_trash(&items[1..2])
        .expect("the item comes back another way");
    harness.activate("Undo");
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    assert!(harness.names("Alert").is_empty());
}

#[gpui::test]
fn with_nothing_selected_nothing_goes_to_trash(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.press("backspace");
    harness.cx.run_until_parked();
    assert_eq!(harness.items(), ["magpie"]);
    assert_eq!(
        fixture
            .library()
            .reader()
            .and_then(|reader| reader.summary())
            .map(|summary| summary.trashed)
            .ok(),
        Some(0)
    );
}

#[gpui::test]
fn an_item_in_use_asks_before_leaving(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture.use_on_page("Trip.md", &items[1..]);
    fixture.use_on_page("Birds.md", &items[1..]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    harness.press("backspace");
    harness.wait_for_name("Dialog", "Move 1 item to Trash?");
    assert_eq!(
        harness.descriptions("Dialog"),
        ["It appears on 2 pages. Moving to Trash removes nothing from pages."]
    );
    harness.activate("Cancel");
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    harness.press("backspace");
    harness.wait_for_name("Button", "Cancel");
    harness.activate_in_dialog("Move to Trash");
    harness.wait_for_items(&["jay"]);
    harness.wait_for_name("Button", "Undo");
}

#[gpui::test]
fn an_item_arrives_and_another_leaves_along_with_the_trashed_one(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay", "magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    select_first(&mut harness);
    fixture
        .library()
        .move_to_trash(&items[1..2])
        .expect("another program deletes the jay");
    fixture.add(&fixture.photo("wren"));
    harness.press("backspace");
    harness.wait_for_items(&["crow", "wren"]);
}

#[gpui::test]
fn trash_shows_what_left_and_puts_it_back(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay", "magpie"]);
    fixture
        .library()
        .move_to_trash(&items[..2])
        .expect("the items go to Trash");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Trash");
    harness.wait_for_items(&["crow", "jay"]);
    assert!(!harness.names("Button").contains(&"Import".to_owned()));
    select_first(&mut harness);
    harness.press("backspace");
    harness.activate("Put back");
    harness.wait_for_items(&["crow"]);
    harness.wait_for_name("Status", "1 item put back.");
    harness.activate("All");
    harness.wait_for_items(&["jay", "magpie"]);
}

#[gpui::test]
fn empty_trash_says_how_long_items_stay(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Trash");
    harness.wait_for("the sentence", |harness| {
        harness
            .texts()
            .contains(&"What you delete stays here for 30 days.".to_owned())
    });
}

#[gpui::test]
fn the_item_menu_also_moves_to_trash(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Move to Trash");
    harness.wait_for_items(&["jay"]);
}

#[gpui::test]
fn undo_stays_visible_during_an_import(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let files: Vec<_> = (0..40)
        .map(|number| {
            let path = fixture.folder().join(format!("{number}.txt"));
            std::fs::write(&path, number.to_string()).expect("the folder accepts writes");
            path
        })
        .collect();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 40");
    harness.tab_to_without_running("Items");
    harness.press_without_running("home");
    harness.press_without_running("backspace");
    harness.run_until_shown("Status", "1 item in Trash.");
    harness.cx.run_until_parked();
    assert_eq!(harness.names("Status"), ["1 item in Trash."]);
    harness.wait_for_name("Status", "40 files added.");
}

#[gpui::test]
fn dragging_to_trash_takes_the_grabbed_photo_even_if_the_list_changes(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Import");
    harness.press_down(FIRST_PHOTO);
    for step in [10.0, 20.0, 30.0] {
        harness.drag_to(FIRST_PHOTO + point(px(step), px(step)));
    }
    harness.answer_path_prompt(Some(vec![crow]));
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    harness.drag_to(SIDEBAR_TRASH);
    harness.release_at(SIDEBAR_TRASH);
    harness.wait_for("one item fewer", |harness| harness.items().len() == 2);
    assert_eq!(harness.items(), ["crow", "jay"]);
}

#[gpui::test]
fn dropping_files_on_trash_adds_nothing(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(SIDEBAR_TRASH, &[crow]);
    harness.wait_for_name("Status", "Trash only takes items from the library.");
    assert_eq!(harness.items(), ["magpie"]);
}

#[gpui::test]
fn dropping_with_trash_open_goes_to_the_inbox(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture
        .library()
        .move_to_trash(&items[..1])
        .expect("the item goes to Trash");
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Trash");
    harness.wait_for_items(&["jay"]);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
}
