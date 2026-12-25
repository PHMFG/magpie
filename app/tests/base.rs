#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod support;

use gpui::TestAppContext;
use rookery::store::Error;
use support::Fixture;

#[gpui::test]
fn choosing_files_on_the_first_run_screen_creates_the_library_with_them(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let magpie_photo = fixture.photo("pega");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Escolher arquivos");
    harness.activate("Escolher arquivos");
    assert!(fixture.location().known_path().is_none());
    harness.answer_path_prompt(Some(vec![magpie_photo]));
    harness.wait_for_items(&["pega"]);
    assert!(fixture.location().known_path().is_some());
}

#[gpui::test]
fn giving_up_choosing_on_the_first_run_screen_creates_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Escolher arquivos");
    harness.activate("Escolher arquivos");
    harness.answer_path_prompt(None);
    assert!(fixture.location().known_path().is_none());
    harness.wait_for_name("Button", "Escolher arquivos");
}

#[gpui::test]
fn the_mosaic_shows_photos_without_the_extension_in_the_name(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["gralha", "pega"]);
    fixture.open(cx).wait_for_items(&["gralha", "pega"]);
}

#[gpui::test]
fn a_file_without_a_preview_also_has_a_name(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let odd_file = fixture.folder().join("receita.xyz");
    std::fs::write(&odd_file, "sal").expect("a pasta temporária aceita escrita");
    fixture.add(&odd_file);
    fixture.open(cx).wait_for_items(&["pega", "receita"]);
}

#[gpui::test]
fn the_chosen_folder_shows_only_what_is_in_it(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    let mut library = fixture.library();
    let folder = library
        .create_folder("Pretas", None)
        .expect("a pasta é criada");
    library
        .add_to_folder(&items[..1], folder)
        .expect("o item entra na pasta");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    harness.activate("Pretas");
    harness.wait_for_items(&["gralha"]);
}

#[gpui::test]
fn a_name_changed_by_another_program_shows_up(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["gralha", "pega"]);
    fixture
        .library()
        .rename(items[0], "corvo.png")
        .expect("o item muda de nome");
    harness.activate("Tudo");
    harness.wait_for_items(&["corvo", "pega"]);
}

#[gpui::test]
fn a_missing_library_says_what_to_do(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("a biblioteca foi criada");
    std::fs::rename(&folder, fixture.folder().join("outro lugar")).expect("a pasta muda de nome");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Procurar a biblioteca");
    assert!(!folder.exists());
}

#[gpui::test]
fn a_library_without_its_database_says_what_to_do_and_does_not_start_empty(
    cx: &mut TestAppContext,
) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let folder = fixture
        .location()
        .known_path()
        .expect("a biblioteca foi criada");
    fixture.lose_database();
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Procurar a biblioteca");
    let error = Error::LostDatabase {
        path: folder.join("rookery.db"),
    };
    let texts = harness.texts();
    assert!(texts.contains(&error.what_happened()), "{texts:?}");
    assert!(texts.contains(&error.next_step().to_owned()), "{texts:?}");
    assert!(matches!(
        fixture.location().create(),
        Err(Error::LostDatabase { .. })
    ));
    assert!(!folder.join("rookery.db").exists());
}

#[gpui::test]
fn the_selection_stays_when_another_program_changes_the_list(cx: &mut TestAppContext) {
    let (fixture, items) = Fixture::with_photos(&["corvo", "gralha", "pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["corvo", "gralha", "pega"]);
    harness.tab_to("Itens");
    harness.press("end");
    assert_eq!(harness.selected(), ["corvo"]);
    fixture
        .library()
        .move_to_trash(&items[2..])
        .expect("o item vai para a lixeira");
    harness.activate("Tudo");
    harness.wait_for_items(&["corvo", "gralha"]);
    assert_eq!(harness.selected(), ["corvo"]);
}

#[gpui::test]
fn a_collapsed_sidebar_can_come_back(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["pega"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["pega"]);
    harness.activate("Esconder a barra");
    harness.wait_for_name("Button", "Mostrar a barra");
    harness.activate("Mostrar a barra");
    harness.wait_for("a barra volta", |harness| {
        !harness
            .names("Button")
            .contains(&"Mostrar a barra".to_owned())
    });
}
