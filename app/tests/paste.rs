#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod support;

use std::io::Cursor;

use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat, TestAppContext};
use image::{Rgb, RgbImage};
use support::{Fixture, Harness};

fn copy_image(harness: &Harness) {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(64, 48, Rgb([0, 93, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a imagem vira PNG");
    let image = Image::from_bytes(ImageFormat::Png, bytes.into_inner());
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&image));
}

fn wait_for_pasted(harness: &mut Harness, expected_count: usize) {
    harness.wait_for("a imagem colada", |harness| {
        let items = harness.items();
        items.len() == expected_count && items.iter().any(|name| name.starts_with("Imagem colada "))
    });
}

#[gpui::test]
fn pasting_an_image_creates_an_item_with_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 2);
    harness.wait_for_name("Status", "Imagem guardada.");
}

#[gpui::test]
fn pasting_with_a_folder_open_adds_to_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    fixture
        .library()
        .create_folder("Azuis", None)
        .expect("a pasta é criada");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Azuis");
    harness.wait_for_name("Button", "Escolher arquivos");
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 1);
}

#[gpui::test]
fn pasting_files_copied_in_finder_also_adds(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
            [crow].into_iter().collect(),
        ))],
    });
    harness.press("cmd-v");
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn pasting_text_says_there_is_no_image(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_string("pega".to_owned()));
    harness.press("cmd-v");
    harness.wait_for_name("Status", "Não há imagem nem arquivo para colar.");
    assert_eq!(harness.items(), ["pega"]);
}

#[gpui::test]
fn pasting_on_the_first_run_screen_creates_the_library_with_the_image(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Escolher arquivos");
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 1);
}

#[gpui::test]
fn pasting_with_trash_open_goes_to_the_inbox(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture
        .library()
        .move_to_trash(&items[..1])
        .expect("o item vai para a lixeira");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Lixeira");
    harness.wait_for_items(&["gralha"]);
    copy_image(&harness);
    harness.press("cmd-v");
    wait_for_pasted(&mut harness, 2);
}
