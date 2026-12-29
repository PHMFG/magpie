#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    TestAppContext, point, px,
};
use rookery::store::{FolderId, ItemId, Query};
use support::{Fixture, Harness};

const FIRST_PHOTO: Point<Pixels> = point(px(260.0), px(110.0));
const FIRST_FOLDER: Point<Pixels> = point(px(60.0), px(300.0));
const SECOND_FOLDER: Point<Pixels> = point(px(60.0), px(330.0));
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const FILES_IN_A_LONG_IMPORT: usize = 400;

struct Shelf {
    fixture: Fixture,
    items: Vec<ItemId>,
}

impl Shelf {
    fn with_photos(names: &[&str]) -> Self {
        let (fixture, items) = Fixture::with_photos(names);
        Self { fixture, items }
    }

    fn create_folder(&self, name: &str, parent: Option<FolderId>, items: &[ItemId]) -> FolderId {
        let mut library = self.fixture.library();
        let folder = library
            .create_folder(name, parent)
            .expect("the folder is created");
        if !items.is_empty() {
            library
                .add_to_folder(items, folder)
                .expect("the items go into the folder");
        }
        folder
    }

    fn folders_of(&self, item: ItemId) -> Vec<FolderId> {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.details(item))
            .expect("the item exists")
            .folders
    }

    fn folders_of_named(&self, name: &str) -> Vec<FolderId> {
        let library = self.fixture.library();
        let reader = library.reader().expect("the library answers");
        let items = reader
            .item_ids(&Query::default())
            .expect("the library answers");
        items
            .into_iter()
            .map(|item| reader.details(item).expect("the item exists"))
            .find(|details| details.name == name)
            .expect("there is an item with this name")
            .folders
    }

    fn folder_names(&self) -> Vec<String> {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.folders())
            .expect("the library answers")
            .into_iter()
            .map(|folder| folder.name)
            .collect()
    }

    fn trashed_count(&self) -> usize {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.summary())
            .expect("the library answers")
            .trashed
    }
}

fn select_first(harness: &mut Harness) {
    harness.tab_to("Items");
    harness.press("home");
}

fn type_new_folder_for_first(harness: &mut Harness, name: &str) {
    select_first(harness);
    harness.press("f");
    harness.choose_in_menu("New folder");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input(name);
}

fn click_without_running(harness: &mut Harness, position: Point<Pixels>) {
    let press = MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    let release = MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
    };
    harness.cx.update(|window, cx| {
        window.dispatch_event(PlatformInput::MouseDown(press), cx);
        window.dispatch_event(PlatformInput::MouseUp(release), cx);
    });
}

fn open_with_a_long_import_into_birds(shelf: &Shelf, cx: &mut TestAppContext) -> Harness {
    shelf.create_folder("Birds", None, &shelf.items);
    let files = shelf.fixture.texts(FILES_IN_A_LONG_IMPORT);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.activate("Birds");
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 400");
    harness
}

fn ask_to_delete_birds_without_running(harness: &mut Harness) -> usize {
    harness.tab_to_without_running("Folder actions");
    harness.press_without_running("enter");
    harness.run_until_shown("MenuItem", "Delete folder");
    harness.press_without_running("end");
    harness.press_without_running("enter");
    harness.run_until_shown("AlertDialog", "Delete the folder Birds?");
    let question = harness.current_descriptions("AlertDialog").remove(0);
    question
        .split(' ')
        .find_map(|word| word.parse().ok())
        .expect("the question says how many items there are")
}

fn run_until_two_more_steps(harness: &mut Harness) {
    for _ in 0..2 {
        let before = harness.current_names("Status");
        while harness.current_names("Status") == before {
            assert!(harness.cx.executor().tick(), "the import goes on");
        }
    }
}

fn drag(harness: &mut Harness, from: Point<Pixels>, until: Point<Pixels>, modifiers: Modifiers) {
    harness.press_down(from);
    for step in [10.0, 20.0, 30.0] {
        harness.drag_to(from + point(px(step), px(step)));
    }
    harness.drag_to(until);
    harness.release_with(until, modifiers);
}

#[gpui::test]
fn creating_a_folder_from_the_sidebar_asks_for_the_name(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("New folder");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("Birds");
    harness.press("enter");
    harness.wait_for_name("Button", "Birds");
    assert_eq!(shelf.folder_names(), ["Birds"]);
}

#[gpui::test]
fn deleting_a_letter_of_the_name_only_deletes_the_letter(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("Birdss");
    harness.press("backspace");
    harness.press("enter");
    harness.wait_for_name("Button", "Birds");
    assert_eq!(harness.items(), ["jay", "magpie"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn with_a_question_open_the_delete_key_does_not_trash_the_photo(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.tab_to("Cancel");
    harness.press("backspace");
    harness.press("enter");
    harness.wait_for("the question closed", |harness| {
        harness.names("Dialog").is_empty()
    });
    assert_eq!(harness.items(), ["jay", "magpie"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn the_letter_f_in_a_folder_name_only_types(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("f");
    harness.press("enter");
    harness.wait_for_name("Button", "f");
    assert!(harness.names("MenuItem").is_empty());
}

#[gpui::test]
fn the_f_key_adds_the_item_to_a_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let birds = shelf.create_folder("Birds", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    select_first(&mut harness);
    harness.press("f");
    harness.choose_in_menu("Birds");
    harness.wait_for_name("Status", "1 item added to Birds.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [birds]);
    assert!(shelf.folders_of(shelf.items[0]).is_empty());
    harness.wait_for("the count", |harness| {
        harness.value("Button", "Birds") == Some("1".into())
    });
    harness.activate("Undo");
    harness.wait_for("the count comes back", |harness| {
        harness.value("Button", "Birds") == Some("0".into())
    });
    assert!(shelf.folders_of(shelf.items[1]).is_empty());
}

#[gpui::test]
fn a_folder_created_from_an_item_starts_with_it(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    select_first(&mut harness);
    harness.press("f");
    harness.choose_in_menu("New folder");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("Birds");
    harness.press("enter");
    harness.wait_for_name("Status", "1 item added to Birds.");
    assert_eq!(shelf.folders_of(shelf.items[0]).len(), 1);
}

#[gpui::test]
fn the_new_folder_receives_the_asked_item_even_if_the_selection_changes(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    type_new_folder_for_first(&mut harness, "Birds");
    harness.press_without_running("enter");
    harness.press_without_running("right");
    harness.wait_for_name("Status", "1 item added to Birds.");
    assert_eq!(shelf.folders_of(shelf.items[1]).len(), 1);
    assert!(shelf.folders_of(shelf.items[0]).is_empty());
}

#[gpui::test]
fn the_new_folder_receives_the_item_even_if_the_person_opens_another_place(
    cx: &mut TestAppContext,
) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    shelf.create_folder("Other", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    type_new_folder_for_first(&mut harness, "Birds");
    harness.press_without_running("enter");
    click_without_running(&mut harness, FIRST_FOLDER);
    harness.wait_for_name("Status", "1 item added to Birds.");
    assert_eq!(shelf.folders_of(shelf.items[1]).len(), 1);
    harness.wait_for_items(&[]);
}

#[gpui::test]
fn moving_to_a_new_folder_keeps_unselected_items_in_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let birds = shelf.create_folder("Birds", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Birds");
    harness.wait_for_name("Button", "Folder actions");
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Move to folder");
    harness.choose_in_menu("New folder");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("Destination");
    harness.press_without_running("enter");
    harness.press_without_running("right");
    harness.wait_for_name("Status", "1 item moved to Destination.");
    assert_eq!(shelf.folders_of(shelf.items[0]), [birds]);
    assert!(!shelf.folders_of(shelf.items[1]).contains(&birds));
}

#[gpui::test]
fn the_notice_says_the_folder_name_as_it_was_stored(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    type_new_folder_for_first(&mut harness, "  Pa\u{301}ssaros   do  sul ");
    harness.press("enter");
    harness.wait_for_name("Status", "1 item added to Pássaros do sul.");
    assert_eq!(shelf.folder_names(), ["Pássaros do sul"]);
}

#[gpui::test]
fn adding_keeps_the_selection_when_another_item_left_at_the_same_time(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["crow", "jay", "magpie"]);
    shelf.create_folder("Birds", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    select_first(&mut harness);
    shelf
        .fixture
        .library()
        .move_to_trash(&shelf.items[1..2])
        .expect("the item goes to Trash");
    harness.press("f");
    harness.choose_in_menu("Birds");
    harness.wait_for_name("Status", "1 item added to Birds.");
    harness.wait_for_items(&["crow", "magpie"]);
    assert_eq!(harness.selected(), ["magpie"]);
}

#[gpui::test]
fn when_only_part_of_the_selection_leaves_the_rest_stays_selected(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["crow", "jay", "magpie"]);
    let birds = shelf.create_folder("Birds", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    harness.activate("Inbox");
    select_first(&mut harness);
    harness.press("shift-right");
    harness.press("f");
    harness.arrow_to_in_menu("Birds");
    harness.press_without_running("enter");
    harness.run_until_shown("Status", "2 items added to Birds.");
    shelf
        .fixture
        .library()
        .remove_from_folder(&shelf.items[1..2], birds)
        .expect("the folder exists");
    harness.wait_for_items(&["crow", "jay"]);
    assert_eq!(harness.selected(), ["jay"]);
}

#[gpui::test]
fn the_delete_question_does_not_replace_the_one_the_person_opened(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    shelf.create_folder("Birds", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.arrow_to_in_menu("Delete folder");
    harness.press_without_running("enter");
    harness.press_without_running("cmd-shift-n");
    harness.wait_for_name("Dialog", "New folder");
    harness.cx.simulate_input("Black");
    harness.press("enter");
    harness.wait_for_name("Button", "Black");
    assert!(harness.names("AlertDialog").is_empty());
    assert_eq!(shelf.folder_names(), ["Birds", "Black"]);
}

#[gpui::test]
fn dragging_between_folders_moves_and_with_option_keeps_both(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let birds = shelf.create_folder("Birds", None, &shelf.items);
    let posters = shelf.create_folder("Posters", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Birds");
    harness.wait_for_name("Button", "Folder actions");
    drag(&mut harness, FIRST_PHOTO, SECOND_FOLDER, Modifiers::alt());
    harness.wait_for_name("Status", "1 item added to Posters.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [birds, posters]);
    assert_eq!(harness.items(), ["jay", "magpie"]);
    harness.click(MouseButton::Left, FIRST_PHOTO);
    drag(
        &mut harness,
        FIRST_PHOTO,
        SECOND_FOLDER,
        Modifiers::default(),
    );
    harness.wait_for_items(&["jay"]);
    assert_eq!(shelf.folders_of(shelf.items[1]), [posters]);
}

#[gpui::test]
fn removing_from_the_open_folder_keeps_the_item_in_the_other(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    shelf.create_folder("Birds", None, &shelf.items);
    let black_birds = shelf.create_folder("Black", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Birds");
    harness.wait_for_name("Button", "Folder actions");
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Remove from Birds");
    harness.wait_for_items(&["jay"]);
    harness.wait_for_name("Status", "1 item removed from Birds.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [black_birds]);
    harness.activate("Undo");
    harness.wait_for_items(&["jay", "magpie"]);
}

#[gpui::test]
fn deleting_a_folder_keeps_the_items_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    let parent = shelf.create_folder("References", None, &[]);
    let child = shelf.create_folder("Songbirds", Some(parent), &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder References?");
    assert_eq!(
        harness.descriptions("AlertDialog"),
        ["It has 2 items. The folder inside is deleted too."]
    );
    assert!(
        harness
            .texts()
            .contains(&"The items stay in All and in other folders.".to_owned())
    );
    harness.activate_in_dialog("Delete folder");
    harness.wait_for_name("Status", "Folder References deleted.");
    assert!(shelf.folder_names().is_empty());
    assert_eq!(shelf.trashed_count(), 0);
    assert_eq!(harness.items(), ["jay", "magpie"]);
    harness.activate("Undo");
    harness.wait_for_name("Button", "Songbirds");
    assert_eq!(shelf.folders_of(shelf.items[0]), [child]);
}

#[gpui::test]
fn deleting_a_folder_with_its_items_moves_them_to_trash(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    shelf.create_folder("Birds", None, &shelf.items[..1]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Birds");
    harness.wait_for_items(&["jay"]);
    harness.activate("Folder actions");
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder Birds?");
    harness.tab_to("What to do with the items");
    harness.press("right");
    harness.activate_in_dialog("Delete folder");
    harness.wait_for_name("Status", "Folder Birds deleted, 1 item in Trash.");
    harness.wait_for_items(&["magpie"]);
    assert_eq!(shelf.trashed_count(), 1);
    harness.activate("Undo");
    harness.wait_for_items(&["jay", "magpie"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn files_that_arrive_after_the_question_stay_out_of_trash(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay"]);
    let mut harness = open_with_a_long_import_into_birds(&shelf, cx);
    let asked = ask_to_delete_birds_without_running(&mut harness);
    run_until_two_more_steps(&mut harness);
    harness.tab_to_without_running("What to do with the items");
    harness.press_without_running("right");
    harness.tab_to_without_running("Delete folder");
    harness.press_without_running("enter");
    harness.wait_for("the folder to leave", |_| shelf.folder_names().is_empty());
    harness.wait_for_start("Status", "Folder Birds deleted, ");
    assert_eq!(shelf.trashed_count(), asked);
    let notice = harness.names("Status").remove(0);
    assert!(notice.starts_with(&format!("Folder Birds deleted, {asked} items in Trash. ")));
    assert!(notice.ends_with(" items that arrived later are in the Inbox."));
    harness.activate("Undo");
    harness.wait_for("the items to come back", |_| shelf.trashed_count() == 0);
    assert_eq!(shelf.folder_names(), ["Birds"]);
}

#[gpui::test]
fn an_import_stopped_by_the_delete_says_where_the_last_files_are(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay"]);
    let mut harness = open_with_a_long_import_into_birds(&shelf, cx);
    ask_to_delete_birds_without_running(&mut harness);
    harness.tab_to_without_running("Delete folder");
    harness.press_without_running("enter");
    harness.wait_for_start("Status", "Folder Birds deleted.");
    harness.wait_for("the import to say it stopped", |harness| {
        harness
            .names("Alert")
            .iter()
            .any(|notice| notice.contains(" before stopping, the last 8 in the Inbox, "))
    });
}

#[gpui::test]
fn a_file_dropped_while_deleting_the_open_folder_does_not_leave_with_it(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay", "magpie"]);
    shelf.create_folder("Birds", None, &shelf.items[..1]);
    let crow = shelf.fixture.photo("crow");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.activate("Birds");
    harness.wait_for_items(&["jay"]);
    harness.activate("Folder actions");
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder Birds?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 file added in the Inbox.");
    harness.tab_to("What to do with the items");
    harness.press("right");
    harness.activate_in_dialog("Delete folder");
    harness.wait_for_name("Status", "Folder Birds deleted, 1 item in Trash.");
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn a_file_dropped_while_deleting_the_parent_of_the_open_folder_stays_out_of_it(
    cx: &mut TestAppContext,
) {
    let shelf = Shelf::with_photos(&["jay"]);
    let parent = shelf.create_folder("References", None, &[]);
    shelf.create_folder("Birds", Some(parent), &shelf.items);
    let crow = shelf.fixture.photo("crow");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.activate("Birds");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder References?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 file added in the Inbox.");
    assert!(shelf.folders_of_named("crow.png").is_empty());
}

#[gpui::test]
fn a_file_dropped_while_deleting_another_folder_goes_to_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay"]);
    shelf.create_folder("Birds", None, &[]);
    let flight = shelf.create_folder("Flight", None, &shelf.items);
    let crow = shelf.fixture.photo("crow");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.activate("Flight");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder Birds?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 file added.");
    assert_eq!(shelf.folders_of_named("crow.png"), [flight]);
}

#[gpui::test]
fn giving_up_deleting_adds_to_the_open_folder_again(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay"]);
    let birds = shelf.create_folder("Birds", None, &shelf.items);
    let crow = shelf.fixture.photo("crow");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.activate("Birds");
    harness.activate("Folder actions");
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder Birds?");
    harness.activate("Cancel");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "jay"]);
    assert_eq!(shelf.folders_of_named("crow.png"), [birds]);
}

#[gpui::test]
fn the_notice_names_the_folder_when_it_is_not_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["jay"]);
    let birds = shelf.create_folder("Birds", None, &[]);
    let crow = shelf.fixture.photo("crow");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.drop_files(FIRST_FOLDER, &[crow]);
    harness.wait_for_name("Status", "1 file added in Birds.");
    assert_eq!(shelf.folders_of_named("crow.png"), [birds]);
}

#[gpui::test]
fn undoing_a_delete_restores_the_rest_when_an_item_already_returned(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["crow", "jay", "magpie"]);
    let birds = shelf.create_folder("Birds", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Delete folder");
    harness.wait_for_name("AlertDialog", "Delete the folder Birds?");
    harness.tab_to("What to do with the items");
    harness.press("right");
    harness.activate_in_dialog("Delete folder");
    harness.wait_for_name("Status", "Folder Birds deleted, 3 items in Trash.");
    shelf
        .fixture
        .library()
        .restore_from_trash(&shelf.items[..1])
        .expect("the item comes back another way");
    harness.activate("Undo");
    harness.wait_for_items(&["crow", "jay", "magpie"]);
    assert!(harness.names("Alert").is_empty());
    assert_eq!(shelf.trashed_count(), 0);
    assert_eq!(shelf.folders_of(shelf.items[2]), [birds]);
}

#[gpui::test]
fn renaming_and_moving_a_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let birds = shelf.create_folder("Birds", None, &[]);
    let references = shelf.create_folder("References", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Rename");
    harness.wait_for_name("Dialog", "Rename folder");
    harness.cx.simulate_input("Owls");
    harness.press("enter");
    harness.wait_for_name("Button", "Owls");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Move into");
    harness.choose_in_menu("References");
    harness.wait_for_name("Status", "Owls is now inside References.");
    let parent = |shelf: &Shelf| {
        let reader = shelf.fixture.library().reader().expect("the library opens");
        let folders = reader.folders().expect("the library answers");
        folders
            .into_iter()
            .find(|folder| folder.id == birds)
            .and_then(|folder| folder.parent)
    };
    assert_eq!(parent(&shelf), Some(references));
    harness.activate("Undo");
    harness.wait_for("the folder comes back", |_| parent(&shelf).is_none());
}

#[gpui::test]
fn the_sidebar_shows_a_third_level_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["magpie"]);
    let parent = shelf.create_folder("References", None, &[]);
    let child = shelf.create_folder("Songbirds", Some(parent), &[]);
    shelf.create_folder("Corvids", Some(child), &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.wait_for_name("Button", "Corvids");
    harness.wait_for("the parent counts the ones inside", |harness| {
        harness.value("Button", "References") == Some("1".into())
    });
    let reader = shelf.fixture.library().reader().expect("the library opens");
    assert_eq!(reader.folders().map(|folders| folders.len()).ok(), Some(3));
}
