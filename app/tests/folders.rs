#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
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
            .expect("a pasta é criada");
        if !items.is_empty() {
            library
                .add_to_folder(items, folder)
                .expect("os itens entram na pasta");
        }
        folder
    }

    fn folders_of(&self, item: ItemId) -> Vec<FolderId> {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.details(item))
            .expect("o item existe")
            .folders
    }

    fn folders_of_named(&self, name: &str) -> Vec<FolderId> {
        let library = self.fixture.library();
        let reader = library.reader().expect("a biblioteca responde");
        let items = reader
            .item_ids(&Query::default())
            .expect("a biblioteca responde");
        items
            .into_iter()
            .map(|item| reader.details(item).expect("o item existe"))
            .find(|details| details.name == name)
            .expect("há um item com esse nome")
            .folders
    }

    fn folder_names(&self) -> Vec<String> {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.folders())
            .expect("a biblioteca responde")
            .into_iter()
            .map(|folder| folder.name)
            .collect()
    }

    fn trashed_count(&self) -> usize {
        self.fixture
            .library()
            .reader()
            .and_then(|reader| reader.summary())
            .expect("a biblioteca responde")
            .trashed
    }
}

fn select_first(harness: &mut Harness) {
    harness.tab_to("Itens");
    harness.press("home");
}

fn type_new_folder_for_first(harness: &mut Harness, name: &str) {
    select_first(harness);
    harness.press("f");
    harness.choose_in_menu("Nova pasta");
    harness.wait_for_name("Dialog", "Nova pasta");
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
    let shelf = Shelf::with_photos(&["pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Nova pasta");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("Aves");
    harness.press("enter");
    harness.wait_for_name("Button", "Aves");
    assert_eq!(shelf.folder_names(), ["Aves"]);
}

#[gpui::test]
fn deleting_a_letter_of_the_name_only_deletes_the_letter(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("Avess");
    harness.press("backspace");
    harness.press("enter");
    harness.wait_for_name("Button", "Aves");
    assert_eq!(harness.items(), ["gralha", "pega"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn with_a_question_open_the_delete_key_does_not_trash_the_photo(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.tab_to("Cancelar");
    harness.press("backspace");
    harness.press("enter");
    harness.wait_for("a pergunta fechou", |harness| {
        harness.names("Dialog").is_empty()
    });
    assert_eq!(harness.items(), ["gralha", "pega"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn the_letter_f_in_a_folder_name_only_types(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    select_first(&mut harness);
    harness.press("cmd-shift-n");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("f");
    harness.press("enter");
    harness.wait_for_name("Button", "f");
    assert!(harness.names("MenuItem").is_empty());
}

#[gpui::test]
fn the_f_key_adds_the_item_to_a_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let birds = shelf.create_folder("Aves", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    select_first(&mut harness);
    harness.press("f");
    harness.choose_in_menu("Aves");
    harness.wait_for_name("Status", "1 item adicionado a Aves.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [birds]);
    assert!(shelf.folders_of(shelf.items[0]).is_empty());
    harness.wait_for("a contagem", |harness| {
        harness.value("Button", "Aves") == Some("1".into())
    });
    harness.activate("Desfazer");
    harness.wait_for("a contagem volta", |harness| {
        harness.value("Button", "Aves") == Some("0".into())
    });
    assert!(shelf.folders_of(shelf.items[1]).is_empty());
}

#[gpui::test]
fn a_folder_created_from_an_item_starts_with_it(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    select_first(&mut harness);
    harness.press("f");
    harness.choose_in_menu("Nova pasta");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("Aves");
    harness.press("enter");
    harness.wait_for_name("Status", "1 item adicionado a Aves.");
    assert_eq!(shelf.folders_of(shelf.items[0]).len(), 1);
}

#[gpui::test]
fn the_new_folder_receives_the_asked_item_even_if_the_selection_changes(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    type_new_folder_for_first(&mut harness, "Aves");
    harness.press_without_running("enter");
    harness.press_without_running("right");
    harness.wait_for_name("Status", "1 item adicionado a Aves.");
    assert_eq!(shelf.folders_of(shelf.items[1]).len(), 1);
    assert!(shelf.folders_of(shelf.items[0]).is_empty());
}

#[gpui::test]
fn the_new_folder_receives_the_item_even_if_the_person_opens_another_place(
    cx: &mut TestAppContext,
) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    shelf.create_folder("Outra", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    type_new_folder_for_first(&mut harness, "Aves");
    harness.press_without_running("enter");
    click_without_running(&mut harness, FIRST_FOLDER);
    harness.wait_for_name("Status", "1 item adicionado a Aves.");
    assert_eq!(shelf.folders_of(shelf.items[1]).len(), 1);
    harness.wait_for_items(&[]);
}

#[gpui::test]
fn moving_to_a_new_folder_keeps_unselected_items_in_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let birds = shelf.create_folder("Aves", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Aves");
    harness.wait_for_name("Button", "Ações da pasta");
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Mover para a pasta");
    harness.choose_in_menu("Nova pasta");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("Destino");
    harness.press_without_running("enter");
    harness.press_without_running("right");
    harness.wait_for_name("Status", "1 item movido para Destino.");
    assert_eq!(shelf.folders_of(shelf.items[0]), [birds]);
    assert!(!shelf.folders_of(shelf.items[1]).contains(&birds));
}

#[gpui::test]
fn the_notice_says_the_folder_name_as_it_was_stored(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    type_new_folder_for_first(&mut harness, "  Pa\u{301}ssaros   do  sul ");
    harness.press("enter");
    harness.wait_for_name("Status", "1 item adicionado a Pássaros do sul.");
    assert_eq!(shelf.folder_names(), ["Pássaros do sul"]);
}

#[gpui::test]
fn adding_keeps_the_selection_when_another_item_left_at_the_same_time(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["corvo", "gralha", "pega"]);
    shelf.create_folder("Aves", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    select_first(&mut harness);
    shelf
        .fixture
        .library()
        .move_to_trash(&shelf.items[1..2])
        .expect("o item vai para a lixeira");
    harness.press("f");
    harness.choose_in_menu("Aves");
    harness.wait_for_name("Status", "1 item adicionado a Aves.");
    harness.wait_for_items(&["corvo", "pega"]);
    assert_eq!(harness.selected(), ["pega"]);
}

#[gpui::test]
fn when_only_part_of_the_selection_leaves_the_rest_stays_selected(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["corvo", "gralha", "pega"]);
    let birds = shelf.create_folder("Aves", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    harness.activate("Entrada");
    select_first(&mut harness);
    harness.press("shift-right");
    harness.press("f");
    harness.arrow_to_in_menu("Aves");
    harness.press_without_running("enter");
    harness.run_until_shown("Status", "2 itens adicionados a Aves.");
    shelf
        .fixture
        .library()
        .remove_from_folder(&shelf.items[1..2], birds)
        .expect("a pasta existe");
    harness.wait_for_items(&["corvo", "gralha"]);
    assert_eq!(harness.selected(), ["gralha"]);
}

#[gpui::test]
fn the_delete_question_does_not_replace_the_one_the_person_opened(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    shelf.create_folder("Aves", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.arrow_to_in_menu("Apagar a pasta");
    harness.press_without_running("enter");
    harness.press_without_running("cmd-shift-n");
    harness.wait_for_name("Dialog", "Nova pasta");
    harness.cx.simulate_input("Pretas");
    harness.press("enter");
    harness.wait_for_name("Button", "Pretas");
    assert!(harness.names("AlertDialog").is_empty());
    assert_eq!(shelf.folder_names(), ["Aves", "Pretas"]);
}

#[gpui::test]
fn dragging_between_folders_moves_and_with_option_keeps_both(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let birds = shelf.create_folder("Aves", None, &shelf.items);
    let posters = shelf.create_folder("Cartazes", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Aves");
    harness.wait_for_name("Button", "Ações da pasta");
    drag(&mut harness, FIRST_PHOTO, SECOND_FOLDER, Modifiers::alt());
    harness.wait_for_name("Status", "1 item adicionado a Cartazes.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [birds, posters]);
    assert_eq!(harness.items(), ["gralha", "pega"]);
    harness.click(MouseButton::Left, FIRST_PHOTO);
    drag(
        &mut harness,
        FIRST_PHOTO,
        SECOND_FOLDER,
        Modifiers::default(),
    );
    harness.wait_for_items(&["gralha"]);
    assert_eq!(shelf.folders_of(shelf.items[1]), [posters]);
}

#[gpui::test]
fn removing_from_the_open_folder_keeps_the_item_in_the_other(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    shelf.create_folder("Aves", None, &shelf.items);
    let black_birds = shelf.create_folder("Pretas", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Aves");
    harness.wait_for_name("Button", "Ações da pasta");
    harness.click(MouseButton::Right, FIRST_PHOTO);
    harness.choose_in_menu("Tirar de Aves");
    harness.wait_for_items(&["gralha"]);
    harness.wait_for_name("Status", "1 item tirado de Aves.");
    assert_eq!(shelf.folders_of(shelf.items[1]), [black_birds]);
    harness.activate("Desfazer");
    harness.wait_for_items(&["gralha", "pega"]);
}

#[gpui::test]
fn deleting_a_folder_keeps_the_items_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    let parent = shelf.create_folder("Referências", None, &[]);
    let child = shelf.create_folder("Pássaros", Some(parent), &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Referências?");
    assert_eq!(
        harness.descriptions("AlertDialog"),
        ["Ela tem 2 itens e 1 pasta dentro, que sai junto."]
    );
    assert!(
        harness
            .texts()
            .contains(&"Os itens continuam em Tudo e nas outras pastas.".to_owned())
    );
    harness.activate_in_dialog("Apagar a pasta");
    harness.wait_for_name("Status", "Pasta Referências apagada.");
    assert!(shelf.folder_names().is_empty());
    assert_eq!(shelf.trashed_count(), 0);
    assert_eq!(harness.items(), ["gralha", "pega"]);
    harness.activate("Desfazer");
    harness.wait_for_name("Button", "Pássaros");
    assert_eq!(shelf.folders_of(shelf.items[0]), [child]);
}

#[gpui::test]
fn deleting_a_folder_with_its_items_moves_them_to_trash(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    shelf.create_folder("Aves", None, &shelf.items[..1]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Aves");
    harness.wait_for_items(&["gralha"]);
    harness.activate("Ações da pasta");
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Aves?");
    harness.tab_to("O que fazer com os itens");
    harness.press("right");
    harness.activate_in_dialog("Apagar a pasta");
    harness.wait_for_name("Status", "Pasta Aves apagada, 1 item na lixeira.");
    harness.wait_for_items(&["pega"]);
    assert_eq!(shelf.trashed_count(), 1);
    harness.activate("Desfazer");
    harness.wait_for_items(&["gralha", "pega"]);
    assert_eq!(shelf.trashed_count(), 0);
}

#[gpui::test]
fn a_file_dropped_while_deleting_the_open_folder_does_not_leave_with_it(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha", "pega"]);
    shelf.create_folder("Aves", None, &shelf.items[..1]);
    let crow = shelf.fixture.photo("corvo");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Aves");
    harness.wait_for_items(&["gralha"]);
    harness.activate("Ações da pasta");
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Aves?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado na Entrada.");
    harness.tab_to("O que fazer com os itens");
    harness.press("right");
    harness.activate_in_dialog("Apagar a pasta");
    harness.wait_for_name("Status", "Pasta Aves apagada, 1 item na lixeira.");
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn a_file_dropped_while_deleting_the_parent_of_the_open_folder_stays_out_of_it(
    cx: &mut TestAppContext,
) {
    let shelf = Shelf::with_photos(&["gralha"]);
    let parent = shelf.create_folder("Referências", None, &[]);
    shelf.create_folder("Aves", Some(parent), &shelf.items);
    let crow = shelf.fixture.photo("corvo");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha"]);
    harness.activate("Aves");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Referências?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado na Entrada.");
    assert!(shelf.folders_of_named("corvo.png").is_empty());
}

#[gpui::test]
fn a_file_dropped_while_deleting_another_folder_goes_to_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha"]);
    shelf.create_folder("Aves", None, &[]);
    let flight = shelf.create_folder("Voo", None, &shelf.items);
    let crow = shelf.fixture.photo("corvo");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha"]);
    harness.activate("Voo");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Aves?");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado.");
    assert_eq!(shelf.folders_of_named("corvo.png"), [flight]);
}

#[gpui::test]
fn giving_up_deleting_adds_to_the_open_folder_again(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha"]);
    let birds = shelf.create_folder("Aves", None, &shelf.items);
    let crow = shelf.fixture.photo("corvo");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha"]);
    harness.activate("Aves");
    harness.activate("Ações da pasta");
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Aves?");
    harness.activate("Cancelar");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "gralha"]);
    assert_eq!(shelf.folders_of_named("corvo.png"), [birds]);
}

#[gpui::test]
fn the_notice_names_the_folder_when_it_is_not_the_open_one(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["gralha"]);
    let birds = shelf.create_folder("Aves", None, &[]);
    let crow = shelf.fixture.photo("corvo");
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["gralha"]);
    harness.drop_files(FIRST_FOLDER, &[crow]);
    harness.wait_for_name("Status", "1 arquivo guardado em Aves.");
    assert_eq!(shelf.folders_of_named("corvo.png"), [birds]);
}

#[gpui::test]
fn undoing_a_delete_restores_the_rest_when_an_item_already_returned(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["corvo", "gralha", "pega"]);
    let birds = shelf.create_folder("Aves", None, &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Apagar a pasta");
    harness.wait_for_name("AlertDialog", "Apagar a pasta Aves?");
    harness.tab_to("O que fazer com os itens");
    harness.press("right");
    harness.activate_in_dialog("Apagar a pasta");
    harness.wait_for_name("Status", "Pasta Aves apagada, 3 itens na lixeira.");
    shelf
        .fixture
        .library()
        .restore_from_trash(&shelf.items[..1])
        .expect("o item volta por outro caminho");
    harness.activate("Desfazer");
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    assert!(harness.names("Alert").is_empty());
    assert_eq!(shelf.trashed_count(), 0);
    assert_eq!(shelf.folders_of(shelf.items[2]), [birds]);
}

#[gpui::test]
fn renaming_and_moving_a_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    let birds = shelf.create_folder("Aves", None, &[]);
    let references = shelf.create_folder("Referências", None, &[]);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Renomear");
    harness.wait_for_name("Dialog", "Renomear a pasta");
    harness.cx.simulate_input("Pássaros");
    harness.press("enter");
    harness.wait_for_name("Button", "Pássaros");
    harness.click(MouseButton::Right, FIRST_FOLDER);
    harness.choose_in_menu("Pôr dentro de");
    harness.choose_in_menu("Referências");
    harness.wait_for_name("Status", "Pássaros agora fica em Referências.");
    let parent = |shelf: &Shelf| {
        let reader = shelf.fixture.library().reader().expect("a biblioteca abre");
        let folders = reader.folders().expect("a biblioteca responde");
        folders
            .into_iter()
            .find(|folder| folder.id == birds)
            .and_then(|folder| folder.parent)
    };
    assert_eq!(parent(&shelf), Some(references));
    harness.activate("Desfazer");
    harness.wait_for("a pasta volta", |_| parent(&shelf).is_none());
}

#[gpui::test]
fn the_sidebar_shows_a_third_level_folder(cx: &mut TestAppContext) {
    let shelf = Shelf::with_photos(&["pega"]);
    let parent = shelf.create_folder("Referências", None, &[]);
    let child = shelf.create_folder("Pássaros", Some(parent), &[]);
    shelf.create_folder("Corvídeos", Some(child), &shelf.items);
    let mut harness = shelf.fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.wait_for_name("Button", "Corvídeos");
    harness.wait_for("a mãe conta as de dentro", |harness| {
        harness.value("Button", "Referências") == Some("1".into())
    });
    let reader = shelf.fixture.library().reader().expect("a biblioteca abre");
    assert_eq!(reader.folders().map(|folders| folders.len()).ok(), Some(3));
}
