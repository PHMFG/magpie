#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    ExternalPaths, FileDropEvent, MouseButton, Pixels, PlatformInput, Point, TestAppContext, point,
    px, size,
};
use support::{Fixture, Harness};

const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const TOOLBAR_STRIP: Point<Pixels> = point(px(600.0), px(30.0));
const NOTICE: Point<Pixels> = point(px(690.0), px(858.0));
const FIRST_PHOTO: Point<Pixels> = point(px(260.0), px(110.0));
const FIRST_SIDEBAR_FOLDER: Point<Pixels> = point(px(60.0), px(298.0));
const SIDEBAR_END: Point<Pixels> = point(px(60.0), px(600.0));
const NARROW_WIDTH: Pixels = px(700.0);
const HEIGHT: Pixels = px(900.0);
const NOTICE_RISE: Duration = Duration::from_secs(1);
const LEFT_OUT_QUESTION: &str = "Copy the list of what was left out?";
const QUESTION: &str = "Move 1 item to Trash?";

fn open_with_a_question(fixture: &Fixture, cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.tab_to("Items");
    harness.press("home");
    harness.press("backspace");
    harness.wait_for_name("Dialog", QUESTION);
    harness
}

fn open_with_sidebar_overlay(fixture: &Fixture, cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.cx.simulate_resize(size(NARROW_WIDTH, HEIGHT));
    harness.wait_for("the sidebar to collapse", |harness| {
        !is_sidebar_visible(harness)
    });
    harness.activate("Show sidebar");
    harness.wait_for("the sidebar to open", is_sidebar_visible);
    harness
}

fn is_sidebar_visible(harness: &mut Harness) -> bool {
    harness.names("Button").iter().any(|name| name == "Recent")
}

fn drop_after_swapping(harness: &mut Harness, first: &[PathBuf], others: &[PathBuf]) {
    let position = PANEL_CENTER;
    let entering = |files: &[PathBuf]| FileDropEvent::Entered {
        position,
        paths: ExternalPaths(files.iter().cloned().collect()),
    };
    harness.cx.update(|window, cx| {
        for event in [
            entering(first),
            FileDropEvent::Exited,
            entering(others),
            FileDropEvent::Submit { position },
        ] {
            window.dispatch_event(PlatformInput::FileDrop(event), cx);
        }
    });
}

#[gpui::test]
fn with_a_question_open_the_file_is_added_and_the_question_stays(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture.use_on_page("Trip.md", &items);
    let crow = fixture.photo("crow");
    let mut harness = open_with_a_question(&fixture, cx);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 file added.");
    assert_eq!(harness.names("Dialog"), [QUESTION]);
}

#[gpui::test]
fn answering_after_a_drop_only_moves_what_the_question_said(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture.use_on_page("Trip.md", &items);
    let crow = fixture.photo("crow");
    let mut harness = open_with_a_question(&fixture, cx);
    let selected = harness.selected();
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 file added.");
    harness.activate_in_dialog("Move to Trash");
    let mut remaining = vec!["crow", "jay", "magpie"];
    remaining.retain(|name| *name != selected[0]);
    harness.wait_for_items(&remaining);
}

#[gpui::test]
fn with_the_left_out_list_open_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let missing = ["one", "two"].map(|name| fixture.folder().join(name));
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &missing);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
    assert_eq!(harness.names("Dialog"), [LEFT_OUT_QUESTION]);
}

#[gpui::test]
fn with_the_menu_open_the_file_is_added_and_the_menu_keeps_the_same_photo(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.wait_for_name("MenuItem", "Move to Trash");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
    harness.choose_in_menu("Move to Trash");
    harness.wait_for_items(&["crow"]);
}

#[gpui::test]
fn beside_the_sidebar_overlay_folders_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = open_with_sidebar_overlay(&fixture, cx);
    harness.drop_files(SIDEBAR_END, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn on_a_sidebar_overlay_folder_the_file_goes_into_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    fixture
        .library()
        .create_folder("Black", None)
        .expect("the folder is created");
    let crow = fixture.photo("crow");
    let mut harness = open_with_sidebar_overlay(&fixture, cx);
    harness.drop_files(FIRST_SIDEBAR_FOLDER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
    harness.activate("Black");
    harness.wait_for_items(&["crow"]);
}

#[gpui::test]
fn on_the_toolbar_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(TOOLBAR_STRIP, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn on_top_of_a_notice_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay", "magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    harness.click(MouseButton::Left, FIRST_PHOTO);
    harness.press("backspace");
    harness.wait_for_name("Status", "1 item in Trash.");
    harness.cx.executor().advance_clock(NOTICE_RISE);
    harness.cx.update(|window, _| window.refresh());
    harness.drop_files(NOTICE, &[crow]);
    harness.wait_for_items(&["crow", "jay"]);
}

#[gpui::test]
fn swapping_files_mid_gesture_adds_the_right_ones(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture.use_on_page("Trip.md", &items);
    let (crow, thrush) = (fixture.photo("crow"), fixture.photo("thrush"));
    let mut harness = open_with_a_question(&fixture, cx);
    drop_after_swapping(&mut harness, &[crow], &[thrush]);
    harness.wait_for_items(&["jay", "magpie", "thrush"]);
}
