#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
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
const LEFT_OUT_QUESTION: &str = "Copiar a lista do que ficou de fora?";
const QUESTION: &str = "Mover 1 item para a lixeira?";

fn open_with_a_question(fixture: &Fixture, cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.tab_to("Itens");
    harness.press("home");
    harness.press("backspace");
    harness.wait_for_name("Dialog", QUESTION);
    harness
}

fn open_with_sidebar_overlay(fixture: &Fixture, cx: &mut TestAppContext) -> Harness {
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.cx.simulate_resize(size(NARROW_WIDTH, HEIGHT));
    harness.wait_for("a barra se recolher", |harness| {
        !is_sidebar_visible(harness)
    });
    harness.activate("Mostrar a barra");
    harness.wait_for("a barra abrir", is_sidebar_visible);
    harness
}

fn is_sidebar_visible(harness: &mut Harness) -> bool {
    harness
        .names("Button")
        .iter()
        .any(|name| name == "Recentes")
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
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items);
    let crow = fixture.photo("corvo");
    let mut harness = open_with_a_question(&fixture, cx);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado.");
    assert_eq!(harness.names("Dialog"), [QUESTION]);
}

#[gpui::test]
fn answering_after_a_drop_only_moves_what_the_question_said(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items);
    let crow = fixture.photo("corvo");
    let mut harness = open_with_a_question(&fixture, cx);
    let selected = harness.selected();
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado.");
    harness.activate_in_dialog("Mover para a lixeira");
    let mut remaining = vec!["corvo", "gralha", "pega"];
    remaining.retain(|name| *name != selected[0]);
    harness.wait_for_items(&remaining);
}

#[gpui::test]
fn with_the_left_out_list_open_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let missing = ["um", "dois"].map(|name| fixture.folder().join(name));
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &missing);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
    assert_eq!(harness.names("Dialog"), [LEFT_OUT_QUESTION]);
}

#[gpui::test]
fn with_the_menu_open_the_file_is_added_and_the_menu_keeps_the_same_photo(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.wait_for_name("MenuItem", "Mover para a lixeira");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
    harness.choose_in_menu("Mover para a lixeira");
    harness.wait_for_items(&["corvo"]);
}

#[gpui::test]
fn beside_the_sidebar_overlay_folders_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = open_with_sidebar_overlay(&fixture, cx);
    harness.drop_files(SIDEBAR_END, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn on_a_sidebar_overlay_folder_the_file_goes_into_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    fixture
        .library()
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    let crow = fixture.photo("corvo");
    let mut harness = open_with_sidebar_overlay(&fixture, cx);
    harness.drop_files(FIRST_SIDEBAR_FOLDER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
    harness.activate("Pretas");
    harness.wait_for_items(&["corvo"]);
}

#[gpui::test]
fn on_the_toolbar_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(TOOLBAR_STRIP, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn on_top_of_a_notice_the_file_is_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.click(MouseButton::Left, FIRST_PHOTO);
    harness.press("backspace");
    harness.wait_for_name("Status", "1 item na lixeira.");
    harness.cx.executor().advance_clock(NOTICE_RISE);
    harness.cx.update(|window, _| window.refresh());
    harness.drop_files(NOTICE, &[crow]);
    harness.wait_for_items(&["corvo", "gralha"]);
}

#[gpui::test]
fn swapping_files_mid_gesture_adds_the_right_ones(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items);
    let (crow, thrush) = (fixture.photo("corvo"), fixture.photo("sabia"));
    let mut harness = open_with_a_question(&fixture, cx);
    drop_after_swapping(&mut harness, &[crow], &[thrush]);
    harness.wait_for_items(&["gralha", "pega", "sabia"]);
}
