#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod support;

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    ClipboardItem, ExternalPaths, FileDropEvent, Pixels, PlatformInput, Point, TestAppContext,
    point, px,
};
use rookery::store::{Query, Rule};
use support::{Fixture, Harness};

const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const INSPECTOR: Point<Pixels> = point(px(1300.0), px(400.0));
const LEFT_OUT_QUESTION: &str = "Copiar a lista do que ficou de fora?";
const LONGER_THAN_A_NOTICE: Duration = Duration::from_secs(60);
const FIRST_SIDEBAR_FOLDER: Point<Pixels> = point(px(60.0), px(298.0));

fn texts(fixture: &Fixture, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|number| {
            let path = fixture.folder().join(format!("{number}.txt"));
            std::fs::write(&path, number.to_string()).expect("a pasta aceita escrita");
            path
        })
        .collect()
}

fn delete(files: &[PathBuf]) {
    for file in files {
        std::fs::remove_file(file).expect("o arquivo existe");
    }
}

fn wait_for_in_list(harness: &mut Harness, names: &[&str]) {
    for name in names {
        harness.wait_for(name, |harness| {
            harness.texts().contains(&(*name).to_owned())
        });
    }
}

fn drop_during_import(harness: &mut Harness, files: &[PathBuf]) {
    let position = PANEL_CENTER;
    let paths = ExternalPaths(files.iter().cloned().collect());
    for event in [
        FileDropEvent::Entered { position, paths },
        FileDropEvent::Submit { position },
    ] {
        harness.cx.update(|window, cx| {
            window.dispatch_event(PlatformInput::FileDrop(event), cx);
        });
    }
}

fn show_from_file_menu(harness: &mut Harness) {
    harness.cx.update(|window, cx| {
        let show_action = cx
            .build_action("magpie::VerDeFora", None)
            .expect("a ação existe");
        window.dispatch_action(show_action, cx);
    });
    harness.cx.run_until_parked();
}

fn is_menu_item_enabled(harness: &mut Harness) -> bool {
    harness.cx.run_until_parked();
    harness.cx.update(|window, cx| {
        let show_action = cx
            .build_action("magpie::VerDeFora", None)
            .expect("a ação existe");
        window.is_action_available(show_action.as_ref(), cx)
    })
}

fn copied(harness: &Harness) -> String {
    harness
        .cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("há um texto copiado")
}

fn count(fixture: &Fixture, query: &Query) -> usize {
    fixture
        .library()
        .reader()
        .and_then(|reader| reader.count(query))
        .expect("a biblioteca responde")
}

#[gpui::test]
fn dropping_on_the_panel_adds_the_file(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.hover_files(PANEL_CENTER, std::slice::from_ref(&crow));
    harness.wait_for_name("Group", "Soltar arquivos");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
    harness.wait_for_name("Status", "1 arquivo guardado.");
    assert!(
        !harness
            .names("Group")
            .contains(&"Soltar arquivos".to_owned())
    );
}

#[gpui::test]
fn dropping_after_using_the_keyboard_also_adds(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.press("tab");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn dropping_outside_the_panel_also_adds_only_once(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(INSPECTOR, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn dropping_on_a_sidebar_folder_adds_inside_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    fixture
        .library()
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(FIRST_SIDEBAR_FOLDER, &[crow]);
    harness.wait_for_items(&["corvo", "pega"]);
    harness.activate("Pretas");
    harness.wait_for_items(&["corvo"]);
}

#[gpui::test]
fn importing_with_a_folder_open_adds_to_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let crow = fixture.photo("corvo");
    fixture
        .library()
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Pretas");
    harness.wait_for_name("Button", "Escolher arquivos");
    harness.activate("Importar");
    harness.answer_path_prompt(Some(vec![crow]));
    harness.wait_for_items(&["corvo"]);
}

#[gpui::test]
fn the_shortcut_opens_the_file_chooser(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.press("cmd-shift-i");
    assert!(harness.cx.did_prompt_for_paths());
}

#[gpui::test]
fn five_hundred_files_are_all_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 500);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Status", "500 arquivos guardados.");
    assert_eq!(count(&fixture, &Query::default()), 501);
}

#[gpui::test]
fn canceling_midway_keeps_what_was_already_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 40);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 8 de 40");
    harness.tab_to_without_running("Cancelar");
    harness.run_until_shown("Status", "Guardando 16 de 40");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Cancelado. 24 arquivos guardados, 16 de fora.");
    assert_eq!(count(&fixture, &Query::default()), 25);
}

#[gpui::test]
fn what_arrives_during_an_import_waits_its_turn(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 24);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files[..20]);
    harness.drop_files(PANEL_CENTER, &files[20..]);
    harness.wait_for_name("Status", "20 arquivos guardados.");
    harness.wait_for_name("Status", "4 arquivos guardados.");
    let unfiled = Query::default().with(Rule::Unfiled);
    assert_eq!(count(&fixture, &unfiled), 25);
}

#[gpui::test]
fn a_missing_file_shows_in_the_notice(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut files = texts(&fixture, 2);
    std::fs::remove_file(&files[0]).expect("o arquivo existe");
    files.push(fixture.photo("corvo"));
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for("o aviso da falha", |harness| {
        harness
            .names("Alert")
            .iter()
            .any(|message| message.starts_with("2 arquivos guardados. 0.txt ficou de fora: "))
    });
    harness.wait_for_items(&["1", "corvo", "pega"]);
}

#[gpui::test]
fn every_left_out_file_stays_on_screen_after_the_notice(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 5);
    delete(&files[..3]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_items(&["3", "4", "pega"]);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("o aviso sair", |harness| harness.names("Alert").is_empty());
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
}

#[gpui::test]
fn a_photo_without_permission_inside_the_folder_says_why(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let trip = fixture.folder().join("Viagem");
    std::fs::create_dir(&trip).expect("a pasta aceita escrita");
    for name in ["corvo", "gralha"] {
        std::fs::rename(fixture.photo(name), trip.join(format!("{name}.png")))
            .expect("a foto muda de pasta");
    }
    std::fs::set_permissions(trip.join("corvo.png"), Permissions::from_mode(0o000))
        .expect("a foto é deste usuário");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &[trip]);
    harness.wait_for_items(&["gralha", "pega"]);
    wait_for_in_list(
        &mut harness,
        &["corvo.png", "Viagem", "Sem permissão para ler."],
    );
}

#[gpui::test]
fn canceling_also_shows_what_had_failed(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 40);
    delete(&files[..2]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 10 de 40");
    harness.tab_to_without_running("Cancelar");
    harness.run_until_shown("Status", "Guardando 18 de 40");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Cancelado. 24 arquivos guardados, 16 de fora.");
    wait_for_in_list(&mut harness, &["0.txt", "1.txt"]);
}

#[gpui::test]
fn after_canceling_you_can_see_what_was_not_reached(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 24);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 8 de 24");
    harness.tab_to_without_running("Cancelar");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Cancelado. 16 arquivos guardados, 8 de fora.");
    assert!(harness.names("Dialog").is_empty());
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("o aviso sair", |harness| harness.names("Status").is_empty());
    show_from_file_menu(&mut harness);
    wait_for_in_list(
        &mut harness,
        &["16.txt", "Não entrou: a importação foi cancelada."],
    );
}

#[gpui::test]
fn copying_the_list_takes_each_path_and_reason(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 40);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.activate_in_dialog("Copiar a lista");
    harness.wait_for_name("Status", "Lista copiada.");
    assert!(harness.names("Dialog").is_empty());
    let expected: Vec<String> = files
        .iter()
        .map(|file| format!("{}\tNão está mais nesse lugar.", file.display()))
        .collect();
    assert_eq!(copied(&harness), expected.join("\n"));
}

#[gpui::test]
fn enter_as_the_list_opens_does_not_replace_the_clipboard(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 3);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_string("um recado".to_owned()));
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("enter");
    harness.press("space");
    assert_eq!(harness.names("Dialog"), [LEFT_OUT_QUESTION]);
    assert_eq!(copied(&harness), "um recado");
}

#[gpui::test]
fn a_list_closed_by_mistake_comes_back_from_the_file_menu(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 3);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    assert!(!is_menu_item_enabled(&mut harness));
    show_from_file_menu(&mut harness);
    assert!(harness.names("Dialog").is_empty());
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("escape");
    harness.wait_for_name("Status", "A lista continua no menu Arquivo.");
    harness.activate("Ver quais");
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("escape");
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("o aviso sair", |harness| harness.names("Status").is_empty());
    assert!(is_menu_item_enabled(&mut harness));
    show_from_file_menu(&mut harness);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
    assert!(!is_menu_item_enabled(&mut harness));
}

#[gpui::test]
fn the_list_scrolls_with_the_keyboard(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 40);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.drop_files(PANEL_CENTER, &files);
    wait_for_in_list(&mut harness, &["0.txt", "5.txt"]);
    harness.press("end");
    wait_for_in_list(&mut harness, &["34.txt", "39.txt"]);
    harness.press("up");
    wait_for_in_list(&mut harness, &["33.txt"]);
    harness.press("home");
    wait_for_in_list(&mut harness, &["0.txt"]);
}

#[gpui::test]
fn the_reason_for_stopping_stays_in_the_list_and_the_copy(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 24);
    let black_birds = fixture
        .library()
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Pretas");
    harness.wait_for_name("Button", "Escolher arquivos");
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 8 de 24");
    fixture
        .library()
        .delete_folder(black_birds)
        .expect("a pasta existe");
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    let reason = "Não entrou: a pasta não existe na biblioteca.";
    wait_for_in_list(&mut harness, &["16.txt", reason]);
    let message = harness.descriptions("Dialog").remove(0);
    assert!(message.contains("ficaram de fora: a pasta não existe na biblioteca; atualize"));
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.activate_in_dialog("Copiar a lista");
    let copied = copied(&harness);
    assert_eq!(copied.lines().count(), 8);
    assert!(copied.lines().all(|row| row.ends_with(reason)));
}

#[gpui::test]
fn the_list_has_what_was_dropped_if_the_library_does_not_open(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 2);
    let library = fixture.library().folder().to_owned();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    std::fs::rename(&library, fixture.folder().join("outro lugar")).expect("a pasta muda");
    harness.drop_files(PANEL_CENTER, &files);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt"]);
    harness.wait_for("o motivo", |harness| {
        harness
            .texts()
            .iter()
            .any(|text| text.starts_with("Não entrou: não há biblioteca em "))
    });
}

#[gpui::test]
fn the_second_list_waits_for_the_first_to_be_closed(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut files = texts(&fixture, 25);
    let second = files.split_off(24);
    delete(&files[..1]);
    delete(&second);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 9 de 24");
    drop_during_import(&mut harness, &second);
    wait_for_in_list(&mut harness, &["0.txt"]);
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    assert!(!harness.texts().contains(&"24.txt".to_owned()));
    harness.press("escape");
    wait_for_in_list(&mut harness, &["24.txt"]);
    assert!(!harness.texts().contains(&"0.txt".to_owned()));
}

#[gpui::test]
fn a_library_that_vanishes_midway_shows_what_was_not_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let files = texts(&fixture, 16);
    let library = fixture.library().folder().to_owned();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Importar");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Guardando 8 de 16");
    std::fs::rename(&library, fixture.folder().join("outro lugar")).expect("a pasta muda");
    harness.wait_for("o aviso da parada", |harness| {
        !harness.names("Alert").is_empty()
    });
    wait_for_in_list(&mut harness, &["8.txt", "9.txt"]);
}

#[gpui::test]
fn dropping_a_folder_on_the_first_run_screen_creates_the_library_with_it(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let birds = fixture.folder().join("Aves");
    std::fs::create_dir(&birds).expect("a pasta aceita escrita");
    std::fs::rename(fixture.photo("pega"), birds.join("pega.png")).expect("a foto muda de pasta");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Escolher arquivos");
    harness.drop_files(PANEL_CENTER, &[birds]);
    harness.wait_for_items(&["pega"]);
    harness.activate("Aves");
    harness.wait_for_items(&["pega"]);
}
