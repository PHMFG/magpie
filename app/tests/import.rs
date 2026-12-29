#[expect(dead_code, reason = "each test uses a part of the support code")]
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
const LEFT_OUT_QUESTION: &str = "Copy the list of what was left out?";
const LONGER_THAN_A_NOTICE: Duration = Duration::from_secs(60);
const FIRST_SIDEBAR_FOLDER: Point<Pixels> = point(px(60.0), px(298.0));

fn texts(fixture: &Fixture, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|number| {
            let path = fixture.folder().join(format!("{number}.txt"));
            std::fs::write(&path, number.to_string()).expect("the folder accepts writes");
            path
        })
        .collect()
}

fn delete(files: &[PathBuf]) {
    for file in files {
        std::fs::remove_file(file).expect("the file exists");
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
            .build_action("magpie::ShowLeftOut", None)
            .expect("the action exists");
        window.dispatch_action(show_action, cx);
    });
    harness.cx.run_until_parked();
}

fn is_menu_item_enabled(harness: &mut Harness) -> bool {
    harness.cx.run_until_parked();
    harness.cx.update(|window, cx| {
        let show_action = cx
            .build_action("magpie::ShowLeftOut", None)
            .expect("the action exists");
        window.is_action_available(show_action.as_ref(), cx)
    })
}

fn copied(harness: &Harness) -> String {
    harness
        .cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("there is copied text")
}

fn count(fixture: &Fixture, query: &Query) -> usize {
    fixture
        .library()
        .reader()
        .and_then(|reader| reader.count(query))
        .expect("the library answers")
}

#[gpui::test]
fn dropping_on_the_panel_adds_the_file(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.hover_files(PANEL_CENTER, std::slice::from_ref(&crow));
    harness.wait_for_name("Group", "Drop files");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
    harness.wait_for_name("Status", "1 file added.");
    assert!(!harness.names("Group").contains(&"Drop files".to_owned()));
}

#[gpui::test]
fn dropping_after_using_the_keyboard_also_adds(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.press("tab");
    harness.drop_files(PANEL_CENTER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn dropping_outside_the_panel_also_adds_only_once(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(INSPECTOR, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
}

#[gpui::test]
fn dropping_on_a_sidebar_folder_adds_inside_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    fixture
        .library()
        .create_folder("Black", None)
        .expect("the folder is created");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(FIRST_SIDEBAR_FOLDER, &[crow]);
    harness.wait_for_items(&["crow", "magpie"]);
    harness.activate("Black");
    harness.wait_for_items(&["crow"]);
}

#[gpui::test]
fn importing_with_a_folder_open_adds_to_it(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let crow = fixture.photo("crow");
    fixture
        .library()
        .create_folder("Black", None)
        .expect("the folder is created");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Black");
    harness.wait_for_name("Button", "Choose files");
    harness.activate("Import");
    harness.answer_path_prompt(Some(vec![crow]));
    harness.wait_for_items(&["crow"]);
}

#[gpui::test]
fn the_shortcut_opens_the_file_chooser(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.press("cmd-shift-i");
    assert!(harness.cx.did_prompt_for_paths());
}

#[gpui::test]
fn five_hundred_files_are_all_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 500);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Status", "500 files added.");
    assert_eq!(count(&fixture, &Query::default()), 501);
}

#[gpui::test]
fn canceling_midway_keeps_what_was_already_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 40);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 40");
    harness.tab_to_without_running("Cancel");
    harness.run_until_shown("Status", "Adding 16 of 40");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Canceled. 24 files added, 16 left out.");
    assert_eq!(count(&fixture, &Query::default()), 25);
}

#[gpui::test]
fn what_arrives_during_an_import_waits_its_turn(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 24);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &files[..20]);
    harness.drop_files(PANEL_CENTER, &files[20..]);
    harness.wait_for_name("Status", "20 files added.");
    harness.wait_for_name("Status", "4 files added.");
    let unfiled = Query::default().with(Rule::Unfiled);
    assert_eq!(count(&fixture, &unfiled), 25);
}

#[gpui::test]
fn a_missing_file_shows_in_the_notice(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut files = texts(&fixture, 2);
    std::fs::remove_file(&files[0]).expect("the file exists");
    files.push(fixture.photo("crow"));
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for("the failure notice", |harness| {
        harness
            .names("Alert")
            .iter()
            .any(|message| message.starts_with("2 files added. 0.txt was left out: "))
    });
    harness.wait_for_items(&["1", "crow", "magpie"]);
}

#[gpui::test]
fn every_left_out_file_stays_on_screen_after_the_notice(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 5);
    delete(&files[..3]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_items(&["3", "4", "magpie"]);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("the notice to leave", |harness| {
        harness.names("Alert").is_empty()
    });
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
}

#[gpui::test]
fn a_photo_without_permission_inside_the_folder_says_why(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let trip = fixture.folder().join("Trip");
    std::fs::create_dir(&trip).expect("the folder accepts writes");
    for name in ["crow", "jay"] {
        std::fs::rename(fixture.photo(name), trip.join(format!("{name}.png")))
            .expect("the photo changes folders");
    }
    std::fs::set_permissions(trip.join("crow.png"), Permissions::from_mode(0o000))
        .expect("the photo belongs to this user");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &[trip]);
    harness.wait_for_items(&["jay", "magpie"]);
    wait_for_in_list(
        &mut harness,
        &["crow.png", "Trip", "No permission to read it."],
    );
}

#[gpui::test]
fn canceling_also_shows_what_had_failed(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 40);
    delete(&files[..2]);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 10 of 40");
    harness.tab_to_without_running("Cancel");
    harness.run_until_shown("Status", "Adding 18 of 40");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Canceled. 24 files added, 16 left out.");
    wait_for_in_list(&mut harness, &["0.txt", "1.txt"]);
}

#[gpui::test]
fn after_canceling_you_can_see_what_was_not_reached(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 24);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 24");
    harness.tab_to_without_running("Cancel");
    harness.press_without_running("enter");
    harness.wait_for_name("Status", "Canceled. 16 files added, 8 left out.");
    assert!(harness.names("Dialog").is_empty());
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("the notice to leave", |harness| {
        harness.names("Status").is_empty()
    });
    show_from_file_menu(&mut harness);
    wait_for_in_list(
        &mut harness,
        &["16.txt", "Not added: the import was canceled."],
    );
}

#[gpui::test]
fn copying_the_list_takes_each_path_and_reason(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 40);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.activate_in_dialog("Copy list");
    harness.wait_for_name("Status", "List copied.");
    assert!(harness.names("Dialog").is_empty());
    let expected: Vec<String> = files
        .iter()
        .map(|file| format!("{}\tIt is no longer there.", file.display()))
        .collect();
    assert_eq!(copied(&harness), expected.join("\n"));
}

#[gpui::test]
fn enter_as_the_list_opens_does_not_replace_the_clipboard(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 3);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness
        .cx
        .write_to_clipboard(ClipboardItem::new_string("a note".to_owned()));
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("enter");
    harness.press("space");
    assert_eq!(harness.names("Dialog"), [LEFT_OUT_QUESTION]);
    assert_eq!(copied(&harness), "a note");
}

#[gpui::test]
fn a_list_closed_by_mistake_comes_back_from_the_file_menu(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 3);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    assert!(!is_menu_item_enabled(&mut harness));
    show_from_file_menu(&mut harness);
    assert!(harness.names("Dialog").is_empty());
    harness.drop_files(PANEL_CENTER, &files);
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("escape");
    harness.wait_for_name("Status", "The list is still in the File menu.");
    harness.activate("Show them");
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    harness.press("escape");
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.wait_for("the notice to leave", |harness| {
        harness.names("Status").is_empty()
    });
    assert!(is_menu_item_enabled(&mut harness));
    show_from_file_menu(&mut harness);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "2.txt"]);
    assert!(!is_menu_item_enabled(&mut harness));
}

#[gpui::test]
fn the_list_scrolls_with_the_keyboard(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 40);
    delete(&files);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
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
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 24);
    let black_birds = fixture
        .library()
        .create_folder("Black", None)
        .expect("the folder is created");
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Black");
    harness.wait_for_name("Button", "Choose files");
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 24");
    fixture
        .library()
        .delete_folder(black_birds)
        .expect("the folder exists");
    harness.wait_for_name("Dialog", LEFT_OUT_QUESTION);
    let reason = "Not added: the folder does not exist in the library.";
    wait_for_in_list(&mut harness, &["16.txt", reason]);
    let message = harness.descriptions("Dialog").remove(0);
    assert!(message.contains("were left out: the folder does not exist in the library; refresh"));
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    harness.activate_in_dialog("Copy list");
    let copied = copied(&harness);
    assert_eq!(copied.lines().count(), 8);
    assert!(copied.lines().all(|row| row.ends_with(reason)));
}

#[gpui::test]
fn the_list_has_what_was_dropped_if_the_library_does_not_open(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 2);
    let library = fixture.library().folder().to_owned();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    std::fs::rename(&library, fixture.folder().join("elsewhere")).expect("the folder changes");
    harness.drop_files(PANEL_CENTER, &files);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt"]);
    harness.wait_for("the reason", |harness| {
        harness
            .texts()
            .iter()
            .any(|text| text.starts_with("Not added: there is no library at "))
    });
}

#[gpui::test]
fn the_second_list_waits_for_the_first_to_be_closed(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut files = texts(&fixture, 25);
    let second = files.split_off(24);
    delete(&files[..1]);
    delete(&second);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 9 of 24");
    drop_during_import(&mut harness, &second);
    wait_for_in_list(&mut harness, &["0.txt"]);
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    assert!(!harness.texts().contains(&"24.txt".to_owned()));
    harness.press("escape");
    wait_for_in_list(&mut harness, &["24.txt"]);
    assert!(!harness.texts().contains(&"0.txt".to_owned()));
}

#[gpui::test]
fn the_file_menu_shows_what_every_import_left_out(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let mut files = texts(&fixture, 25);
    let second = files.split_off(24);
    delete(&files[..2]);
    delete(&second);
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 10 of 24");
    drop_during_import(&mut harness, &second);
    wait_for_in_list(&mut harness, &["0.txt"]);
    harness.press("escape");
    harness.wait_for_name("Status", "The list is still in the File menu.");
    harness.cx.executor().advance_clock(LONGER_THAN_A_NOTICE);
    wait_for_in_list(&mut harness, &["24.txt"]);
    harness.press("escape");
    show_from_file_menu(&mut harness);
    wait_for_in_list(&mut harness, &["0.txt", "1.txt", "24.txt"]);
    assert_eq!(
        harness.descriptions("Dialog"),
        ["3 were left out in 2 imports. Magpie did not touch the originals."]
    );
    harness.activate_in_dialog("Copy list");
    let copied = copied(&harness);
    let names: Vec<_> = copied
        .lines()
        .filter_map(|row| row.split('\t').next()?.rsplit('/').next())
        .collect();
    assert_eq!(names, ["24.txt", "0.txt", "1.txt"]);
}

#[gpui::test]
fn a_library_that_vanishes_midway_shows_what_was_not_added(cx: &mut TestAppContext) {
    let (fixture, _) = Fixture::with_photos(&["magpie"]);
    let files = texts(&fixture, 16);
    let library = fixture.library().folder().to_owned();
    let mut harness = fixture.open(cx);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Import");
    harness.cx.simulate_path_prompt_response(|_| Some(files));
    harness.run_until_shown("Status", "Adding 8 of 16");
    std::fs::rename(&library, fixture.folder().join("elsewhere")).expect("the folder changes");
    harness.wait_for("the stop notice", |harness| {
        !harness.names("Alert").is_empty()
    });
    wait_for_in_list(&mut harness, &["8.txt", "9.txt"]);
}

#[gpui::test]
fn dropping_a_folder_on_the_first_run_screen_creates_the_library_with_it(cx: &mut TestAppContext) {
    let fixture = Fixture::empty();
    let birds = fixture.folder().join("Birds");
    std::fs::create_dir(&birds).expect("the folder accepts writes");
    std::fs::rename(fixture.photo("magpie"), birds.join("magpie.png"))
        .expect("the photo changes folders");
    let mut harness = fixture.open(cx);
    harness.wait_for_name("Button", "Choose files");
    harness.drop_files(PANEL_CENTER, &[birds]);
    harness.wait_for_items(&["magpie"]);
    harness.activate("Birds");
    harness.wait_for_items(&["magpie"]);
}
