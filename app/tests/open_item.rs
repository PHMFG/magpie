#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use std::path::Path;

use gpui::{MouseButton, Pixels, Point, TestAppContext, point, px, size};
use image::{Rgb, RgbImage};
use rookery::store::{FolderId, ItemDetails, ItemId};
use rookery::tokens::ColorMode;
use rookery::ui::ThemeExt;
use support::{Fixture, Harness};

const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const NARROW_WIDTH: f32 = 700.0;

fn open_first(fixture: &Fixture, names: &[&str], cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(names);
    harness.tab_to("Items");
    harness.press("home");
    harness.press("enter");
    harness.wait_for("the item to open", |harness| {
        !harness.names("Image").is_empty()
    });
    harness
}

fn mosaic_order(harness: &mut Harness) -> Vec<String> {
    harness.tab_to("Items");
    harness.press("home");
    let mut order = harness.selected();
    loop {
        harness.press("right");
        let selected = harness.selected();
        if order.ends_with(&selected) {
            return order;
        }
        order.extend(selected);
    }
}

fn is_open(harness: &mut Harness) -> bool {
    harness
        .names("Button")
        .contains(&"Back to the items".to_owned())
}

fn color_mode(harness: &mut Harness) -> ColorMode {
    harness.cx.run_until_parked();
    harness.cx.update(|_, cx| cx.theme().mode)
}

fn wait_for_image(harness: &mut Harness, name: &str) {
    harness.wait_for_name("Image", name);
}

#[gpui::test]
fn closing_goes_back_to_the_same_place_in_the_mosaic(cx: &mut TestAppContext) {
    let names: Vec<String> = (10..90).map(|number| format!("photo {number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    harness.tab_to("Items");
    harness.press("end");
    harness.press("up");
    let (visible, selected) = (harness.items(), harness.selected());
    assert!(visible.len() < names.len());
    harness.press("enter");
    wait_for_image(&mut harness, &selected[0]);
    assert!(harness.items().is_empty());
    harness.press("escape");
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    assert_eq!(harness.items(), visible);
    assert_eq!(harness.selected(), selected);
    assert_eq!(harness.focused().as_deref(), Some("Items"));
}

#[gpui::test]
fn arrows_follow_the_order_of_the_list_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let names = ["crow", "jay", "magpie", "raven"];
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&names);
    let order = mosaic_order(&mut harness);
    assert_eq!(order.len(), names.len());
    harness.press("home");
    harness.press("enter");
    for (position, name) in order.iter().enumerate() {
        wait_for_image(&mut harness, name);
        assert!(harness.texts().contains(&format!("{} of 4", position + 1)));
        harness.press("right");
    }
    assert_eq!(harness.names("Image"), order[3..]);
    for name in order.iter().rev() {
        wait_for_image(&mut harness, name);
        harness.press("left");
    }
    assert_eq!(harness.names("Image"), order[..1]);
}

#[gpui::test]
fn closing_after_the_arrows_shows_the_last_item_seen(cx: &mut TestAppContext) {
    let names: Vec<String> = (10..70).map(|number| format!("photo {number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    harness.tab_to("Items");
    harness.press("home");
    let visible = harness.items();
    harness.press("enter");
    for _ in 1..names.len() {
        harness.press("right");
    }
    harness.wait_for("the last item", |harness| {
        harness.texts().contains(&"60 of 60".to_owned()) && !harness.names("Image").is_empty()
    });
    let last = harness.names("Image");
    assert!(!visible.contains(&last[0]));
    harness.press("escape");
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    assert_eq!(harness.selected(), last);
}

#[gpui::test]
fn zoom_goes_to_the_real_size_and_the_arrows_then_move_the_image(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay"]);
    let large = fixture.folder().join("magpie.png");
    RgbImage::from_pixel(3000, 2000, Rgb([58, 95, 138]))
        .save(&large)
        .expect("the temporary folder accepts writes");
    fixture.add(&large);
    let mut harness = open_first(&fixture, &["jay", "magpie"], cx);
    wait_for_image(&mut harness, "magpie");
    harness.wait_for("the photo to open", |harness| {
        harness.value("Slider", "Zoom").is_some()
    });
    let whole = harness.value("Slider", "Zoom");
    assert_ne!(whole.as_deref(), Some("100%"));
    harness.press("0");
    harness.wait_for("the real size", |harness| {
        harness.value("Slider", "Zoom").as_deref() == Some("100%")
    });
    harness.press("right");
    harness.press("right");
    assert_eq!(harness.names("Image"), ["magpie"]);
    harness.press("9");
    harness.wait_for("the whole photo", |harness| {
        harness.value("Slider", "Zoom") == whole
    });
    harness.press("right");
    wait_for_image(&mut harness, "jay");
}

#[gpui::test]
fn the_window_is_dark_only_while_an_item_is_open(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay"]);
    let mut harness = open_first(&fixture, &["jay"], cx);
    assert_eq!(color_mode(&mut harness), ColorMode::Dark);
    harness.activate("Back to the items");
    harness.wait_for_items(&["jay"]);
    assert_eq!(color_mode(&mut harness), ColorMode::Light);
    harness.press("enter");
    wait_for_image(&mut harness, "jay");
    assert_eq!(color_mode(&mut harness), ColorMode::Dark);
    harness.activate("Inbox");
    harness.wait_for_items(&["jay"]);
    assert_eq!(color_mode(&mut harness), ColorMode::Light);
}

#[gpui::test]
fn a_double_click_opens_the_item(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["jay"]);
    let photo = point(px(260.0), px(110.0));
    harness.click(MouseButton::Left, photo);
    assert!(!is_open(&mut harness));
    harness.double_click(photo);
    wait_for_image(&mut harness, "jay");
}

#[gpui::test]
fn a_file_without_a_picture_says_so_and_the_arrows_go_on(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["jay"]);
    let note = fixture.texts(1).remove(0);
    fixture.add(&note);
    let mut harness = open_first(&fixture, &["0", "jay"], cx);
    let missing = "No picture to show".to_owned();
    let mut seen = Vec::new();
    for key in ["right", "left", "right"] {
        harness.wait_for("the answer", |harness| {
            harness.texts().contains(&missing) || harness.value("Slider", "Zoom").is_some()
        });
        let is_missing = harness.texts().contains(&missing);
        assert_eq!(is_missing, harness.names("Image") == ["0"]);
        seen.push(is_missing);
        harness.press(key);
    }
    assert!(seen.contains(&true) && seen.contains(&false));
}

#[gpui::test]
fn moving_the_open_item_to_trash_opens_the_next_and_undo_keeps_it(cx: &mut TestAppContext) {
    let names = ["crow", "jay", "magpie"];
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&names);
    let order = mosaic_order(&mut harness);
    harness.press("home");
    harness.press("right");
    harness.press("enter");
    wait_for_image(&mut harness, &order[1]);
    harness.press("backspace");
    wait_for_image(&mut harness, &order[2]);
    harness.press("backspace");
    wait_for_image(&mut harness, &order[0]);
    harness.wait_for_name("Status", "1 item in Trash.");
    harness.activate("Undo");
    harness.wait_for("the item to come back", |harness| {
        harness.texts().contains(&"1 of 2".to_owned())
    });
    assert_eq!(harness.names("Image"), order[..1]);
    harness.tab_to(&order[0]);
    harness.press("backspace");
    wait_for_image(&mut harness, &order[2]);
    harness.press("backspace");
    harness.wait_for_name("Button", "Choose files");
    assert!(!is_open(&mut harness));
    assert_eq!(color_mode(&mut harness), ColorMode::Light);
}

#[gpui::test]
fn the_open_item_stays_when_another_program_changes_the_list(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay", "magpie"]);
    let mut harness = open_first(&fixture, &["crow", "jay", "magpie"], cx);
    let open = harness.names("Image").remove(0);
    let other = ["crow", "jay", "magpie"]
        .iter()
        .position(|name| *name != open)
        .expect("there are three");
    trash(&fixture, &items[other..=other]);
    let toucan = fixture.photo("toucan");
    harness.drop_files(PANEL_CENTER, &[toucan]);
    harness.wait_for_name("Status", "1 file added.");
    harness.wait_for("the new count", |harness| {
        harness.texts().iter().any(|text| text.ends_with(" of 3"))
    });
    assert_eq!(harness.names("Image"), [open]);
}

fn trash(fixture: &Fixture, items: &[ItemId]) {
    fixture
        .library()
        .move_to_trash(items)
        .expect("the item goes to Trash");
}

#[gpui::test]
fn with_a_question_or_the_sidebar_on_top_the_arrows_stay_out(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["crow", "jay"]);
    fixture.use_on_page("Birds.md", &items);
    let mut harness = open_first(&fixture, &["crow", "jay"], cx);
    let open = harness.names("Image");
    harness.press("backspace");
    harness.wait_for_name("Dialog", "Move 1 item to Trash?");
    harness.press("right");
    harness.press("left");
    assert_eq!(harness.names("Image"), open);
    harness.press("escape");
    harness.wait_for("the question to close", |harness| {
        harness.names("Dialog").is_empty()
    });
    assert!(is_open(&mut harness));
    harness
        .cx
        .simulate_resize(size(px(NARROW_WIDTH), px(700.0)));
    harness.activate("Show sidebar");
    harness.press("right");
    harness.press("left");
    assert_eq!(harness.names("Image"), open);
    harness.press("escape");
    assert!(is_open(&mut harness));
    harness.press("escape");
    harness.wait_for_items(&["crow", "jay"]);
}

fn open_item_menu(harness: &mut Harness) {
    harness.activate("Item actions");
    harness.wait_for("the menu", |harness| !harness.names("MenuItem").is_empty());
}

fn open_one_with_folder(cx: &mut TestAppContext) -> (Fixture, ItemId, FolderId, Harness) {
    let (fixture, items) = Fixture::with_photos(&["jay"]);
    let birds = fixture
        .library()
        .create_folder("Birds", None)
        .expect("the folder is created");
    let harness = open_first(&fixture, &["jay"], cx);
    (fixture, items[0], birds, harness)
}

fn assert_added_to_birds(harness: &mut Harness, fixture: &Fixture, item: ItemId, birds: FolderId) {
    harness.choose_in_menu("Birds");
    harness.wait_for_name("Status", "1 item added to Birds.");
    assert_eq!(details(fixture, item).folders, [birds]);
    assert!(is_open(harness));
}

fn assert_in_trash(harness: &mut Harness, fixture: &Fixture, item: ItemId) {
    harness.wait_for_name("Status", "1 item in Trash.");
    assert!(details(fixture, item).trashed_at.is_some());
}

fn details(fixture: &Fixture, item: ItemId) -> ItemDetails {
    fixture
        .library()
        .reader()
        .and_then(|reader| reader.details(item))
        .expect("the item exists")
}

#[gpui::test]
fn each_key_in_the_menu_does_what_the_menu_says(cx: &mut TestAppContext) {
    let (_fixture, _, _, mut harness) = open_one_with_folder(cx);
    open_item_menu(&mut harness);
    let mut shown = harness.shortcuts("MenuItem");
    shown.sort();
    assert_eq!(shown, ["F", "⌫"]);

    let (fixture, item, birds, mut harness) = open_one_with_folder(cx);
    open_item_menu(&mut harness);
    harness.choose_in_menu("Add to folder");
    assert_added_to_birds(&mut harness, &fixture, item, birds);
    let (fixture, item, birds, mut harness) = open_one_with_folder(cx);
    harness.press("f");
    assert_added_to_birds(&mut harness, &fixture, item, birds);

    let (fixture, item, _, mut harness) = open_one_with_folder(cx);
    open_item_menu(&mut harness);
    harness.choose_in_menu("Move to Trash");
    assert_in_trash(&mut harness, &fixture, item);
    let (fixture, item, _, mut harness) = open_one_with_folder(cx);
    harness.press("backspace");
    assert_in_trash(&mut harness, &fixture, item);
}

#[gpui::test]
fn closing_the_menu_gives_the_arrows_back_to_the_open_item(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["crow", "jay"]);
    let mut harness = open_first(&fixture, &["crow", "jay"], cx);
    let first = harness.names("Image");
    harness.click(MouseButton::Right, PANEL_CENTER);
    harness.wait_for_name("MenuItem", "Move to Trash");
    harness.press("right");
    assert_eq!(harness.names("Image"), first);
    harness.press("escape");
    harness.wait_for("the menu to close", |harness| {
        harness.names("MenuItem").is_empty()
    });
    assert!(is_open(&mut harness));
    harness.press("right");
    harness.wait_for("the next item", |harness| harness.names("Image") != first);
}

#[gpui::test]
fn in_trash_the_menu_of_the_open_item_only_puts_it_back(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay"]);
    trash(&fixture, &items);
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Trash");
    harness.activate("Trash");
    harness.wait_for_items(&["jay"]);
    harness.tab_to("Items");
    harness.press("home");
    harness.press("enter");
    wait_for_image(&mut harness, "jay");
    open_item_menu(&mut harness);
    assert_eq!(harness.names("MenuItem"), ["Put back"]);
    harness.choose_in_menu("Put back");
    harness.wait_for("the item to leave Trash", |harness| !is_open(harness));
    assert!(details(&fixture, items[0]).trashed_at.is_none());
}

fn pass_quickly_by(middle: &str, fixture: &Fixture, file: &Path, cx: &mut TestAppContext) {
    for number in 10..90 {
        if number == 50 {
            fixture.add(file);
        }
        fixture.add(&fixture.photo(&format!("photo {number}")));
    }
    let mut harness = fixture.open(cx);
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    harness.tab_to("Items");
    harness.press("home");
    harness.press("enter");
    harness.wait_for("the first photo", |harness| {
        harness.value("Slider", "Zoom").is_some()
    });
    let zoom = harness.value("Slider", "Zoom");
    while harness.names("Image") != [middle] {
        harness.press("right");
    }
    for steps in 0..20 {
        harness.press("left");
        harness.press_without_running("right");
        for _ in 0..steps {
            harness.cx.executor().tick();
            harness.cx.update(|window, _| window.refresh());
        }
        harness.press_without_running("right");
        harness.wait_for("the next photo", |harness| {
            harness.names("Image") != [middle] && harness.value("Slider", "Zoom").is_some()
        });
        assert!(
            !harness.texts().contains(&"No picture to show".to_owned()),
            "covered after {steps} steps"
        );
        assert_eq!(harness.value("Slider", "Zoom"), zoom, "after {steps} steps");
        harness.press("left");
        harness.wait_for("the one in the middle", |harness| {
            harness.names("Image") == [middle]
        });
    }
}

#[gpui::test]
fn the_failure_of_one_file_does_not_cover_the_next_photo(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&[]);
    let note = fixture.texts(1).remove(0);
    pass_quickly_by("0", &fixture, &note, cx);
}

#[gpui::test]
fn a_photo_that_opens_late_does_not_take_the_place_of_the_next(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&[]);
    let large = fixture.folder().join("large.png");
    RgbImage::from_pixel(900, 300, Rgb([58, 95, 138]))
        .save(&large)
        .expect("the temporary folder accepts writes");
    pass_quickly_by("large", &fixture, &large, cx);
}

#[gpui::test]
fn a_question_about_an_item_that_left_touches_no_other(cx: &mut TestAppContext) {
    let names = ["crow", "jay", "magpie"];
    let (fixture, items) = Fixture::with_photos(&names);
    fixture.use_on_page("Birds.md", &items);
    let mut harness = open_first(&fixture, &names, cx);
    let open = harness.names("Image").remove(0);
    harness.press("backspace");
    harness.wait_for_name("Dialog", "Move 1 item to Trash?");
    let position = names
        .iter()
        .position(|name| *name == open)
        .expect("it is one of the three");
    trash(&fixture, &items[position..=position]);
    let toucan = fixture.photo("toucan");
    harness.drop_files(PANEL_CENTER, &[toucan]);
    harness.wait_for("the next item", |harness| {
        harness
            .names("Image")
            .first()
            .is_some_and(|name| *name != open)
    });
    harness.activate_in_dialog("Move to Trash");
    harness.wait_for("the answer", |harness| !harness.names("Alert").is_empty());
    let trashed = fixture
        .library()
        .reader()
        .and_then(|reader| reader.summary())
        .expect("the library answers")
        .trashed;
    assert_eq!(trashed, 1);
}

#[gpui::test]
fn the_menu_closes_when_its_item_leaves(cx: &mut TestAppContext) {
    for from_button in [false, true] {
        let names = ["crow", "jay", "magpie"];
        let (fixture, items) = Fixture::with_photos(&names);
        let mut harness = open_first(&fixture, &names, cx);
        let open = harness.names("Image").remove(0);
        if from_button {
            open_item_menu(&mut harness);
        } else {
            harness.press("f");
            harness.wait_for_name("MenuItem", "New folder");
        }
        let position = names
            .iter()
            .position(|name| *name == open)
            .expect("it is one of the three");
        trash(&fixture, &items[position..=position]);
        let toucan = fixture.photo("toucan");
        harness.drop_files(PANEL_CENTER, &[toucan]);
        harness.wait_for("the next item", |harness| {
            harness
                .names("Image")
                .first()
                .is_some_and(|name| *name != open)
        });
        assert!(harness.names("MenuItem").is_empty());
        let next = harness.names("Image");
        harness.press("right");
        harness.wait_for("the arrows to work", |harness| {
            harness.names("Image") != next && !harness.names("Image").is_empty()
        });
    }
}

#[gpui::test]
fn closing_gives_back_the_selection_the_item_was_part_of(cx: &mut TestAppContext) {
    let names = ["crow", "jay", "magpie", "raven", "wren"];
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&names);
    harness.tab_to("Items");
    harness.press("home");
    harness.press("shift-right");
    harness.press("shift-right");
    let mut selected = harness.selected();
    selected.sort();
    assert_eq!(selected.len(), 3);
    harness.press("enter");
    harness.wait_for("the item to open", |harness| {
        !harness.names("Image").is_empty()
    });
    harness.press("escape");
    harness.wait_for_items(&names);
    let mut after = harness.selected();
    after.sort();
    assert_eq!(after, selected);
    harness.press("enter");
    while let [open] = harness.names("Image").as_slice()
        && selected.contains(open)
    {
        harness.press("right");
    }
    let last = harness.names("Image");
    harness.press("escape");
    harness.wait_for_items(&names);
    assert_eq!(harness.selected(), last);
}

#[gpui::test]
fn after_the_list_changes_closing_still_shows_the_last_item_seen(cx: &mut TestAppContext) {
    let names: Vec<String> = (10..70).map(|number| format!("photo {number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (fixture, _) = Fixture::with_photos(&names);
    let mut harness = fixture.open(cx);
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    harness.tab_to("Items");
    harness.press("home");
    harness.press("enter");
    harness.press("backspace");
    harness.wait_for("the item to leave", |harness| {
        harness.texts().contains(&"1 of 59".to_owned())
    });
    for _ in 1..59 {
        harness.press("right");
    }
    harness.wait_for("the last item", |harness| {
        harness.texts().contains(&"59 of 59".to_owned()) && !harness.names("Image").is_empty()
    });
    let last = harness.names("Image");
    harness.press("escape");
    harness.wait_for("the mosaic", |harness| !harness.items().is_empty());
    assert_eq!(harness.selected(), last);
}
