#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod support;

use gpui::{MouseButton, Pixels, Point, TestAppContext, point, px};
use rookery::store::Rating;
use support::{Fixture, Harness};

const FIRST_PHOTO: Point<Pixels> = point(px(260.0), px(110.0));
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const SIDEBAR_TRASH: Point<Pixels> = point(px(60.0), px(230.0));

fn select_first(harness: &mut Harness) {
    harness.tab_to("Itens");
    harness.press("home");
}

#[gpui::test]
fn delete_moves_to_trash_and_undo_puts_back_with_everything(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    let mut library = fixture.library();
    let folder = library
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    library
        .add_to_folder(&items, folder)
        .and_then(|()| library.add_tags(&items, &["ave"]))
        .and_then(|()| library.set_note(items[1], "no fio"))
        .expect("os dados são gravados");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    assert_eq!(harness.selected(), ["pega"]);
    harness.press("backspace");
    harness.wait_for_items(&["gralha"]);
    harness.wait_for_name("Status", "1 item na lixeira.");
    library
        .set_rating(&items[..1], Rating::MAX)
        .expect("outra mudança acontece no meio");
    harness.activate("Desfazer");
    harness.wait_for_items(&["gralha", "pega"]);
    let reader = library.reader().expect("a biblioteca abre");
    let details = reader.details(items[1]).expect("o item voltou");
    assert_eq!(details.folders, [folder]);
    assert_eq!(details.tags, ["ave"]);
    assert_eq!(details.note, "no fio");
}

#[gpui::test]
fn undo_restores_the_rest_when_an_item_already_returned(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["corvo", "gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    select_first(&mut harness);
    harness.press("shift-right");
    harness.press("backspace");
    harness.wait_for_name("Status", "2 itens na lixeira.");
    fixture
        .library()
        .restore_from_trash(&items[1..2])
        .expect("o item volta por outro caminho");
    harness.activate("Desfazer");
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    assert!(harness.names("Alert").is_empty());
}

#[gpui::test]
fn with_nothing_selected_nothing_goes_to_trash(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.press("backspace");
    harness.cx.run_until_parked();
    assert_eq!(harness.items(), ["pega"]);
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
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.use_on_page("Viagem.md", &items[1..]);
    fixture.use_on_page("Aves.md", &items[1..]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    harness.press("backspace");
    harness.wait_for_name("Dialog", "Mover 1 item para a lixeira?");
    assert_eq!(
        harness.descriptions("Dialog"),
        ["Ele aparece em 2 páginas. A lixeira não tira nada das páginas."]
    );
    harness.activate("Cancelar");
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    harness.press("backspace");
    harness.wait_for_name("Button", "Cancelar");
    harness.activate_in_dialog("Mover para a lixeira");
    harness.wait_for_items(&["gralha"]);
    harness.wait_for_name("Button", "Desfazer");
}

#[gpui::test]
fn an_item_arrives_and_another_leaves_along_with_the_trashed_one(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["corvo", "gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    select_first(&mut harness);
    fixture
        .library()
        .move_to_trash(&items[1..2])
        .expect("outro programa exclui a gralha");
    fixture.add(&fixture.photo("melro"));
    harness.press("backspace");
    harness.wait_for_items(&["corvo", "melro"]);
}

#[gpui::test]
fn trash_shows_what_left_and_puts_it_back(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["corvo", "gralha", "pega"]);
    fixture
        .library()
        .move_to_trash(&items[..2])
        .expect("os itens vão para a lixeira");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Lixeira");
    harness.wait_for_items(&["corvo", "gralha"]);
    assert!(!harness.names("Button").contains(&"Importar".to_owned()));
    select_first(&mut harness);
    harness.press("backspace");
    harness.activate("Trazer de volta");
    harness.wait_for_items(&["corvo"]);
    harness.wait_for_name("Status", "1 item de volta.");
    harness.activate("Tudo");
    harness.wait_for_items(&["gralha", "pega"]);
}

#[gpui::test]
fn empty_trash_says_how_long_items_stay(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Lixeira");
    harness.wait_for("a frase", |harness| {
        harness
            .texts()
            .contains(&"O que você excluir fica aqui por 30 dias.".to_owned())
    });
}

#[gpui::test]
fn the_item_menu_also_moves_to_trash(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Mover para a lixeira");
    harness.wait_for_items(&["gralha"]);
}

#[gpui::test]
fn undo_stays_visible_during_an_import(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let files: Vec<_> = (0..40)
        .map(|number| {
            let path = fixture.folder().join(format!("{number}.txt"));
            std::fs::write(&path, number.to_string()).expect("a pasta aceita escrita");
            path
        })
        .collect();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 8 de 40");
    harness.tab_to_without_running("Itens");
    harness.press_without_running("home");
    harness.press_without_running("backspace");
    harness.run_until_shown("Status", "1 item na lixeira.");
    harness.cx.run_until_parked();
    assert_eq!(harness.names("Status"), ["1 item na lixeira."]);
    harness.wait_for_name("Status", "40 arquivos guardados.");
}

#[gpui::test]
fn dragging_to_trash_takes_the_grabbed_photo_even_if_the_list_changes(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Importar");
    harness.press_down(FIRST_PHOTO);
    for step in [10.0, 20.0, 30.0] {
        harness.drag_to(FIRST_PHOTO + point(px(step), px(step)));
    }
    harness.answer_path_prompt(Some(vec![crow]));
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    harness.drag_to(SIDEBAR_TRASH);
    harness.release_at(SIDEBAR_TRASH);
    harness.wait_for("um item a menos", |harness| harness.items().len() == 2);
    assert_eq!(harness.items(), ["corvo", "gralha"]);
}

#[gpui::test]
fn dropping_files_on_trash_adds_nothing(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(SIDEBAR_TRASH, &[crow]);
    harness.wait_for_name("Status", "A lixeira só recebe itens da biblioteca.");
    assert_eq!(harness.items(), ["pega"]);
}

#[gpui::test]
fn dropping_with_trash_open_goes_to_the_inbox(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    fixture
        .library()
        .move_to_trash(&items[..1])
        .expect("o item vai para a lixeira");
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Lixeira");
    harness.wait_for_items(&["gralha"]);
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
}
