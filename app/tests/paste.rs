#[expect(dead_code, reason = "each test uses a part of the support code")]
mod support;

use std::io::Cursor;

use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat, TestAppContext};
use image::{Rgb, RgbImage};
use support::{Fixture, Harness};

fn copy_image(harness: &Harness) {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(64, 48, Rgb([0, 93, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("the image becomes PNG");
    let image = Image::from_bytes(ImageFormat::Png, bytes.into_inner());
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&image));
}

fn wait_for_pasted(harness: &mut Harness, expected_count: usize) {
    harness.wait_for("the pasted image", |harness| {
        let items = harness.items();
        items.len() == expected_count && items.iter().any(|name| name.starts_with("Imagem colada "))
    });
}

#[gpui::test]
fn pasting_an_image_creates_an_item_with_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 2);
    harness.wait_for_name("Status", "Image added.");
}

#[gpui::test]
fn pasting_with_a_folder_open_adds_to_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    fixture
        .library()
        .create_folder("Blues", None)
        .expect("the folder is created");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Blues");
    harness.wait_for_name("Button", "Choose files");
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 1);
}

#[gpui::test]
fn pasting_files_copied_in_finder_also_adds(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
            [crow].into_iter().collect(),
        ))],
    });
    harness.press("cmd-v");
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn pasting_text_says_there_is_no_image(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_string("magpie".to_owned()));
    harness.press("cmd-v");
    harness.wait_for_name("Status", "There is no image or file to paste.");
    assert_eq!(harness.items(), ["magpie"]);
}

#[gpui::test]
fn pasting_on_the_first_run_screen_creates_the_library_with_the_image(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Choose files");
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 1);
}

#[gpui::test]
fn pasting_with_trash_open_goes_to_the_inbox(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["jay", "magpie"]);
    fixture
        .library()
        .move_to_trash(&items[..1])
        .expect("the item goes to Trash");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Trash");
    harness.wait_for_items(&["jay"]);
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 2);
}
