#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod support;

use std::io::Cursor;
use std::time::Duration;

use gpui::{
    ClipboardItem, Image, ImageFormat, Modifiers, MouseButton, MouseDownEvent, Pixels,
    PlatformInput, Point, TestAppContext, point, px, size,
};
use image::{Rgb, RgbImage};
use rookery::store::{Place, Query};
use support::{Fixture, Harness};

const FIRST_PHOTO: Point<Pixels> = point(px(260.0), px(110.0));
const CREATE_FOLDER: &str = "cmd-shift-n";
const MOSAIC_KEYS: [&str; 14] = [
    "backspace",
    "delete",
    "cmd-backspace",
    "cmd-v",
    "cmd-z",
    "cmd-a",
    CREATE_FOLDER,
    "f",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
];
const SIDEBAR_BUTTON: Point<Pixels> = point(px(96.0), px(28.0));
const WIDE_WIDTH: f32 = 1400.0;
const NARROW_WIDTH: f32 = 700.0;
const COMPACT_WIDTH: f32 = 400.0;
const HEIGHT: Pixels = px(700.0);
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const LEFT_OUT_QUESTION: &str = "Copiar a lista do que ficou de fora?";
const QUESTION: &str = "Mover 1 item para a lixeira?";

fn copy_image(harness: &Harness) {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(64, 48, Rgb([0, 93, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a imagem cabe na memória");
    let image = Image::from_bytes(ImageFormat::Png, bytes.into_inner());
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&image));
}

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

fn count_in(fixture: &Fixture, place: Place) -> usize {
    let query = Query {
        place,
        ..Query::default()
    };
    fixture
        .library()
        .reader()
        .and_then(|reader| reader.count(&query))
        .expect("a biblioteca responde")
}

fn open_with_a_photo_selected(fixture: &Fixture, cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    copy_image(&harness);
    harness.tab_to("Itens");
    harness.press("home");
    harness
}

fn assert_nothing_changed(fixture: &Fixture, harness: &mut Harness, key: &str) {
    assert_eq!(harness.selected(), ["pega"], "{key} mudou a escolha");
    assert_eq!(count_in(fixture, Place::Trash), 0, "{key} excluiu");
    assert_eq!(count_in(fixture, Place::Library), 2, "{key} guardou");
}

#[gpui::test]
fn with_the_question_open_keys_do_not_reach_the_photos(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items[1..]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    harness.press("backspace");
    harness.wait_for_name("Dialog", QUESTION);
    for key in MOSAIC_KEYS {
        harness.press(key);
        give_time(&mut harness);
        assert_nothing_changed(&fixture, &mut harness, key);
        assert_eq!(
            harness.names("Dialog"),
            [QUESTION],
            "{key} mexeu na pergunta"
        );
    }
}

#[gpui::test]
fn with_the_left_out_list_keys_do_not_reach_the_photos(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items[1..]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    harness.drop_files(PANEL_CENTER, &[fixture.folder().join("sumiu.txt")]);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    for key in MOSAIC_KEYS {
        harness.press(key);
        give_time(&mut harness);
        assert_nothing_changed(&fixture, &mut harness, key);
        assert_eq!(
            harness.names("Dialog"),
            [LEFT_OUT_QUESTION],
            "{key} mexeu na lista"
        );
    }
}

#[gpui::test]
fn with_the_menu_open_keys_do_not_reach_the_photos(cx: &mut TestAppContext) {
    for key in MOSAIC_KEYS {
        let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
        let mut harness = open_with_a_photo_selected(&fixture, cx);
        harness.click(MouseButton::Right, FIRST_PHOTO);
        harness.wait_for_name("MenuItem", "Mover para a lixeira");
        harness.press(key);
        give_time(&mut harness);
        assert_nothing_changed(&fixture, &mut harness, key);
    }
}

fn resize_width(harness: &mut Harness, width: f32) {
    harness.cx.simulate_resize(size(px(width), HEIGHT));
    give_time(harness);
}

fn open_sidebar_overlay(harness: &mut Harness, width: f32) {
    resize_width(harness, width);
    assert!(!is_sidebar_visible(harness), "a barra já estava aberta");
    let button = harness
        .names("Button")
        .into_iter()
        .find(|name| name.ends_with(" a barra"))
        .expect("há um botão para a barra");
    harness.activate(&button);
    give_time(harness);
    assert!(is_sidebar_visible(harness), "{button} não abriu a barra");
}

fn is_sidebar_visible(harness: &mut Harness) -> bool {
    harness
        .names("Button")
        .iter()
        .any(|name| name == "Recentes")
}

fn assert_keys_stop_at_the_sidebar(fixture: &Fixture, harness: &mut Harness) {
    for key in MOSAIC_KEYS {
        if key == CREATE_FOLDER {
            continue;
        }
        assert!(is_sidebar_visible(harness), "a barra fechou antes de {key}");
        harness.press(key);
        give_time(harness);
        assert_nothing_changed(fixture, harness, key);
    }
    harness.press("enter");
    give_time(harness);
    assert_nothing_changed(fixture, harness, "enter");
}

fn check_keys_under_sidebar_overlay(width: f32, cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    open_sidebar_overlay(&mut harness, width);
    assert_keys_stop_at_the_sidebar(&fixture, &mut harness);
}

#[gpui::test]
fn with_the_sidebar_overlay_keys_do_not_reach_the_photos(cx: &mut TestAppContext) {
    check_keys_under_sidebar_overlay(NARROW_WIDTH, cx);
}

#[gpui::test]
fn in_a_compact_window_keys_also_stop_at_the_sidebar(cx: &mut TestAppContext) {
    check_keys_under_sidebar_overlay(COMPACT_WIDTH, cx);
}

fn check_tab_in_sidebar_overlay(width: f32, cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    open_sidebar_overlay(&mut harness, width);
    assert_eq!(harness.focused().as_deref(), Some("Tudo"));
    for place in ["Entrada", "Recentes"] {
        harness.press("tab");
        give_time(&mut harness);
        assert!(
            is_sidebar_visible(&mut harness),
            "a barra fechou antes de {place}"
        );
        assert_eq!(harness.focused().as_deref(), Some(place));
    }
    assert_nothing_changed(&fixture, &mut harness, "tab");
}

#[gpui::test]
fn tab_walks_the_sidebar_opened_as_an_overlay(cx: &mut TestAppContext) {
    check_tab_in_sidebar_overlay(NARROW_WIDTH, cx);
}

#[gpui::test]
fn in_a_compact_window_tab_also_walks_the_sidebar(cx: &mut TestAppContext) {
    check_tab_in_sidebar_overlay(COMPACT_WIDTH, cx);
}

#[gpui::test]
fn closing_the_sidebar_returns_focus_to_the_button_that_opened_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    open_sidebar_overlay(&mut harness, NARROW_WIDTH);
    harness.press("escape");
    give_time(&mut harness);
    assert!(!is_sidebar_visible(&mut harness));
    assert_eq!(harness.focused().as_deref(), Some("Mostrar a barra"));
    harness.press("enter");
    give_time(&mut harness);
    harness.press("shift-tab");
    assert_eq!(harness.focused().as_deref(), Some("Esconder a barra"));
    harness.press("enter");
    give_time(&mut harness);
    assert!(!is_sidebar_visible(&mut harness));
    assert_eq!(harness.focused().as_deref(), Some("Mostrar a barra"));
}

#[gpui::test]
fn opening_the_sidebar_with_the_mouse_also_takes_keys_from_the_photos(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    resize_width(&mut harness, NARROW_WIDTH);
    harness.tab_to("Itens");
    harness.click(MouseButton::Left, SIDEBAR_BUTTON);
    give_time(&mut harness);
    assert_keys_stop_at_the_sidebar(&fixture, &mut harness);
}

#[gpui::test]
fn closing_the_sidebar_returns_the_keys_with_the_same_selection(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    open_sidebar_overlay(&mut harness, NARROW_WIDTH);
    harness.press("escape");
    give_time(&mut harness);
    assert!(!is_sidebar_visible(&mut harness));
    assert_nothing_changed(&fixture, &mut harness, "esc");
    harness.tab_to("Itens");
    harness.press("backspace");
    harness.wait_for_items(&["gralha"]);
}

#[gpui::test]
fn focusing_the_photos_closes_the_sidebar_overlay(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    open_sidebar_overlay(&mut harness, NARROW_WIDTH);
    harness.tab_to("Itens");
    give_time(&mut harness);
    assert!(!is_sidebar_visible(&mut harness));
    assert_nothing_changed(&fixture, &mut harness, "tab");
    harness.press("end");
    assert_eq!(harness.selected(), ["gralha"]);
}

#[gpui::test]
fn with_the_sidebar_beside_the_photos_keys_work(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["corvo", "gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    harness.tab_to("Itens");
    harness.press("home");
    harness.tab_to("Recentes");
    harness.tab_to("Itens");
    harness.press("backspace");
    harness.wait_for_items(&["corvo", "gralha"]);
    open_sidebar_overlay(&mut harness, NARROW_WIDTH);
    resize_width(&mut harness, WIDE_WIDTH);
    assert!(is_sidebar_visible(&mut harness));
    copy_image(&harness);
    harness.press("cmd-v");
    harness.wait_for("a imagem colada", |_| count_in(&fixture, Place::Library) == 3);
}

#[gpui::test]
fn the_question_closes_a_menu_opened_while_it_was_coming(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items[1..]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    harness.press_without_running("backspace");
    let right_press = MouseDownEvent {
        button: MouseButton::Right,
        position: FIRST_PHOTO,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    harness.cx.update(|window, cx| {
        window.dispatch_event(PlatformInput::MouseDown(right_press), cx);
    });
    harness.wait_for_name("Dialog", QUESTION);
    give_time(&mut harness);
    assert!(harness.names("Menu").is_empty());
    harness.press("escape");
    give_time(&mut harness);
    assert!(harness.names("Dialog").is_empty());
    assert_nothing_changed(&fixture, &mut harness, "esc");
}

#[gpui::test]
fn pressing_delete_twice_asks_once(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items[1..]);
    let mut harness = open_with_a_photo_selected(&fixture, cx);
    harness.press_without_running("backspace");
    harness.press_without_running("backspace");
    harness.wait_for_name("Dialog", QUESTION);
    give_time(&mut harness);
    harness.press("escape");
    give_time(&mut harness);
    assert!(harness.names("Dialog").is_empty());
    assert_eq!(harness.focused().as_deref(), Some("Itens"));
    assert_nothing_changed(&fixture, &mut harness, "esc");
}
