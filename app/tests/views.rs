#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use std::time::Duration;

use gpui::{Pixels, Point, TestAppContext, point, px};
use support::{Fixture, Harness};

const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));

fn give_time(harness: &mut Harness) {
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(5));
        harness
            .cx
            .executor()
            .advance_clock(Duration::from_millis(50));
        harness.cx.run_until_parked();
    }
}

fn change_view(harness: &mut Harness, arrow: &'static str) {
    harness.tab_to("View");
    harness.press(arrow);
    give_time(harness);
}

fn go_to(harness: &mut Harness, place: &str) {
    harness.activate(place);
    give_time(harness);
}

fn open_many(cx: &mut TestAppContext) -> (Fixture, Harness) {
    let names: Vec<String> = (100..220).map(|number| format!("photo {number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    (fixture, harness)
}

#[gpui::test]
fn a_selected_photo_in_sight_stays_in_sight_when_the_view_changes(cx: &mut TestAppContext) {
    let (_fixture, mut harness) = open_many(cx);
    harness.tab_to("Items");
    harness.press("home");
    for _ in 0..12 {
        harness.press("down");
    }
    let selected = harness.selected();
    assert_eq!(selected.len(), 1);
    for (arrow, view) in [
        ("right", "Grid"),
        ("right", "List"),
        ("left", "Grid"),
        ("left", "Mosaic"),
    ] {
        change_view(&mut harness, arrow);
        assert_eq!(harness.chosen_option().as_deref(), Some(view));
        assert_eq!(harness.selected(), selected, "{view}");
    }
}

#[gpui::test]
fn with_nothing_selected_going_back_to_a_view_returns_to_the_same_place(cx: &mut TestAppContext) {
    let (_fixture, mut harness) = open_many(cx);
    let top = harness.items();
    harness.scroll_down(PANEL_CENTER, px(900.0));
    give_time(&mut harness);
    let before = harness.items();
    assert_ne!(before, top);
    for arrow in ["right", "right", "left", "left"] {
        change_view(&mut harness, arrow);
    }
    assert_eq!(harness.items(), before);
}

#[gpui::test]
fn each_folder_opens_in_the_view_it_was_left_in(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    let mut library = fixture.library();
    for name in ["Birds", "Cats"] {
        let folder = library.create_folder(name, None).expect("it is created");
        library.add_to_folder(&items, folder).expect("they go in");
    }
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay", "magpie"]);
    assert_eq!(harness.chosen_option().as_deref(), Some("Mosaic"));
    go_to(&mut harness, "Birds");
    change_view(&mut harness, "right");
    change_view(&mut harness, "right");
    go_to(&mut harness, "Cats");
    assert_eq!(harness.chosen_option().as_deref(), Some("Mosaic"));
    change_view(&mut harness, "right");
    go_to(&mut harness, "All");
    assert_eq!(harness.chosen_option().as_deref(), Some("Mosaic"));
    let mut reopened = fixture.open(cx);
    reopened.wait_for_items(&["jay", "magpie"]);
    for (place, view) in [("Birds", "List"), ("Cats", "Grid"), ("All", "Mosaic")] {
        go_to(&mut reopened, place);
        assert_eq!(reopened.chosen_option().as_deref(), Some(view), "{place}");
    }
}

#[gpui::test]
fn a_view_chosen_a_moment_ago_is_there_on_coming_back(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    harness.tab_to("View");
    harness.press_without_running("right");
    harness.activate("Inbox");
    harness.activate("All");
    give_time(&mut harness);
    assert_eq!(harness.chosen_option().as_deref(), Some("Grid"));
}
