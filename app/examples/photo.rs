use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, ClipboardItem, ExternalPaths, FileDropEvent, HeadlessAppContext, Image,
    ImageFormat, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, PlatformInput, Point, point, px, size,
};
use magpie::{APP, Location, Watch, prepare, root};
use rookery::cli::create_sample;
use rookery::store::{Author, ItemId, Library, Query, Reader};
use rookery::tokens::ColorMode;
use rookery::ui::{Motion, actions, set_color_mode, set_motion};

const ROUNDS: usize = 60;
const PAUSE: Duration = Duration::from_millis(5);
const STEP: Duration = Duration::from_millis(100);
const SAMPLE_ITEMS: usize = 2_481;
const DROPPED_FILES: usize = 128;
const DROPPED_WITH_FAILURES: usize = 24;
const MISSING_FILES: usize = 9;
const TICKS_TO_MIDWAY: usize = 24;
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));
const ROUNDS_TO_NOTICE: usize = 12;
const FIRST_PHOTO: Point<Pixels> = point(px(300.0), px(200.0));
const SECOND_PHOTO: Point<Pixels> = point(px(500.0), px(130.0));
const TRASH_BUTTON: Point<Pixels> = point(px(1050.0), px(30.0));
const EMPTY_CORNER: Point<Pixels> = point(px(1300.0), px(800.0));
const SIDEBAR_FOLDER: Point<Pixels> = point(px(60.0), px(294.0));
const SIDEBAR_PARENT_FOLDER: Point<Pixels> = point(px(60.0), px(298.0));
const MENU_ROW_HEIGHT: f32 = 28.0;
const FIRST_ROW_CENTER: Point<Pixels> = point(px(60.0), px(18.0));
const MENU_DIVIDER: f32 = 9.0;
const SIDEBAR_TRASH: Point<Pixels> = point(px(60.0), px(230.0));
const COLOR_MODES: [(ColorMode, &str); 2] =
    [(ColorMode::Light, "light"), (ColorMode::Dark, "dark")];
const WINDOW_SIZES: [(&str, f32, f32); 3] = [
    ("wide", 1440.0, 900.0),
    ("narrow", 760.0, 700.0),
    ("compact", 344.0, 640.0),
];

type Outcome<T> = Result<T, Box<dyn Error>>;

fn settle(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    for _ in 0..ROUNDS {
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn add_photos(photos: &Path, temp_dir: &Path) -> Outcome<()> {
    let mut library =
        Library::open_or_create(Location::temporary(temp_dir).create()?, Author::screen(APP))?;
    let mut paths: Vec<PathBuf> = std::fs::read_dir(photos)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Outcome<_>>()?;
    paths.sort();
    let items = paths
        .iter()
        .map(|photo| Ok(library.add(photo)?.item()))
        .collect::<Outcome<Vec<ItemId>>>()?;
    let (references, birds) = items.split_at(items.len() / 2);
    let parent = library.create_folder("References", None)?;
    let child = library.create_folder("Birds", Some(parent))?;
    library.add_to_folder(references, parent)?;
    library.add_to_folder(birds, child)?;
    library.add_tags(birds, &["flight"])?;
    Ok(())
}

fn headless() -> Outcome<HeadlessAppContext> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| prepare(ColorMode::Light, cx))?;
    cx.update(|cx| set_motion(cx, Motion::Reduced));
    Ok(cx)
}

fn open_window(
    temp_dir: &Path,
    (width, height): (f32, f32),
    cx: &mut HeadlessAppContext,
) -> Outcome<AnyWindowHandle> {
    let location = Location::temporary(temp_dir);
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
        root(location, Watch::Off, window, cx)
    })?;
    Ok(window.into())
}

fn capture_both_modes(
    window: AnyWindowHandle,
    output: &str,
    cx: &mut HeadlessAppContext,
    mut arrange: impl FnMut(&mut HeadlessAppContext) -> Outcome<()>,
) -> Outcome<()> {
    for (mode, name) in COLOR_MODES {
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, cx)?;
        arrange(cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-{name}.png"))?;
    }
    Ok(())
}

fn capture(temp_dir: &Path, output: &str) -> Outcome<()> {
    let mut cx = headless()?;
    for (size, width, height) in WINDOW_SIZES {
        let window = open_window(temp_dir, (width, height), &mut cx)?;
        capture_both_modes(window, &format!("{output}-{size}"), &mut cx, |_| Ok(()))?;
    }
    Ok(())
}

fn hover_files(
    window: AnyWindowHandle,
    files: &[PathBuf],
    cx: &mut HeadlessAppContext,
) -> Outcome<()> {
    let entered = FileDropEvent::Entered {
        position: PANEL_CENTER,
        paths: ExternalPaths(files.iter().cloned().collect()),
    };
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(entered), cx);
    })?;
    Ok(())
}

fn drop_files(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    let submit = FileDropEvent::Submit {
        position: PANEL_CENTER,
    };
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(submit), cx);
    })?;
    Ok(())
}

fn copy_photos(temp_dir: &Path) -> Outcome<Vec<PathBuf>> {
    let library = Location::temporary(temp_dir)
        .known_path()
        .ok_or("the library was created")?;
    let reader = Reader::open(library)?;
    let items = reader.item_ids(&Query::default())?;
    let dropped_folder = temp_dir.join("dropped");
    std::fs::create_dir_all(&dropped_folder)?;
    items
        .into_iter()
        .rev()
        .take(DROPPED_FILES)
        .map(|item| {
            let copy = dropped_folder.join(reader.details(item)?.name);
            std::fs::copy(reader.original_path(item)?, &copy)?;
            Ok(copy)
        })
        .collect()
}

fn capture_import(temp_dir: &Path, output: &str) -> Outcome<()> {
    let files = copy_photos(temp_dir)?;
    let mut cx = headless()?;
    let (_, width, height) = WINDOW_SIZES[0];
    let window = open_window(temp_dir, (width, height), &mut cx)?;
    capture_both_modes(window, &format!("{output}-dragging"), &mut cx, |cx| {
        hover_files(window, &files, cx)?;
        settle(window, cx)?;
        hover_files(window, &files, cx)?;
        settle(window, cx)
    })?;
    capture_both_modes(window, &format!("{output}-adding"), &mut cx, |cx| {
        hover_files(window, &files, cx)?;
        drop_files(window, cx)?;
        for _ in 0..TICKS_TO_MIDWAY {
            cx.background_executor().tick();
        }
        cx.update_window(window, |_, window, _| window.refresh())?;
        Ok(())
    })
}

fn capture_left_out(temp_dir: &Path, output: &str) -> Outcome<()> {
    let mut files = copy_photos(temp_dir)?;
    files.truncate(DROPPED_WITH_FAILURES);
    for missing in &files[..MISSING_FILES] {
        std::fs::remove_file(missing)?;
    }
    let mut cx = headless()?;
    let (_, width, height) = WINDOW_SIZES[0];
    for (mode, name) in COLOR_MODES {
        let window = open_window(temp_dir, (width, height), &mut cx)?;
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        hover_files(window, &files, &mut cx)?;
        drop_files(window, &mut cx)?;
        wait_for_notice(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-left-out-{name}.png"))?;
    }
    Ok(())
}

fn click(
    window: AnyWindowHandle,
    button: MouseButton,
    position: Point<Pixels>,
    cx: &mut HeadlessAppContext,
) -> Outcome<()> {
    let modifiers = Modifiers::default();
    let events = [
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        }),
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count: 1,
        }),
    ];
    for event in events {
        cx.update_window(window, |_, window, cx| {
            window.dispatch_event(event, cx);
        })?;
    }
    Ok(())
}

fn wait_for_notice(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    for _ in 0..ROUNDS_TO_NOTICE {
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
    }
    Ok(())
}

fn trash_selected(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    click(window, MouseButton::Left, TRASH_BUTTON, cx)?;
    let away = PlatformInput::MouseMove(MouseMoveEvent {
        position: EMPTY_CORNER,
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(away, cx);
    })?;
    wait_for_notice(window, cx)
}

fn set_up_trash(temp_dir: &Path) -> Outcome<()> {
    let folder = Location::temporary(temp_dir)
        .known_path()
        .ok_or("the library was created")?;
    let items = Reader::open(&folder)?.item_ids(&Query::default())?;
    Library::open(&folder, Author::screen(APP))?.move_to_trash(&items[40..54])?;
    let mut notebook = Library::open(&folder, Author::screen("notebook"))?;
    notebook.set_usages("Trip.md", &items[..1])?;
    notebook.set_usages("Birds.md", &items[..1])?;
    Ok(())
}

fn capture_trash(temp_dir: &Path, output: &str) -> Outcome<()> {
    set_up_trash(temp_dir)?;
    let mut cx = headless()?;
    let (_, width, height) = WINDOW_SIZES[0];
    let open = |cx: &mut HeadlessAppContext| open_window(temp_dir, (width, height), cx);
    let window = open(&mut cx)?;
    capture_both_modes(window, &format!("{output}-undo"), &mut cx, |cx| {
        click(window, MouseButton::Left, SECOND_PHOTO, cx)?;
        trash_selected(window, cx)
    })?;
    let window = open(&mut cx)?;
    capture_both_modes(window, &format!("{output}-menu"), &mut cx, |cx| {
        click(window, MouseButton::Right, FIRST_PHOTO, cx)?;
        settle(window, cx)
    })?;
    for (mode, name) in COLOR_MODES {
        let window = open(&mut cx)?;
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        click(window, MouseButton::Left, FIRST_PHOTO, &mut cx)?;
        trash_selected(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-in-use-{name}.png"))?;
    }
    let window = open(&mut cx)?;
    capture_both_modes(window, &format!("{output}-trash"), &mut cx, |cx| {
        click(window, MouseButton::Left, SIDEBAR_TRASH, cx)?;
        settle(window, cx)?;
        click(window, MouseButton::Left, SECOND_PHOTO, cx)?;
        settle(window, cx)
    })
}

fn copy_as_image(photo: &Path, cx: &mut HeadlessAppContext) -> Outcome<()> {
    let image = Image::from_bytes(ImageFormat::Jpeg, std::fs::read(photo)?);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
    Ok(())
}

fn capture_paste(temp_dir: &Path, output: &str) -> Outcome<()> {
    let photos = copy_photos(temp_dir)?;
    let mut cx = headless()?;
    let (_, width, height) = WINDOW_SIZES[0];
    for ((mode, name), photo) in COLOR_MODES.into_iter().zip(&photos) {
        let window = open_window(temp_dir, (width, height), &mut cx)?;
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        click(window, MouseButton::Left, SIDEBAR_FOLDER, &mut cx)?;
        settle(window, &mut cx)?;
        copy_as_image(photo, &mut cx)?;
        cx.update_window(window, |_, window, cx| {
            window.dispatch_action(Box::new(actions::PasteText), cx);
        })?;
        wait_for_notice(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-pasting-{name}.png"))?;
    }
    Ok(())
}

fn menu_row(menu: Point<Pixels>, row: u8, dividers: f32) -> Point<Pixels> {
    let below_offset = f32::from(row) * MENU_ROW_HEIGHT + dividers * MENU_DIVIDER;
    menu + FIRST_ROW_CENTER + point(px(0.0), px(below_offset))
}

fn open_parent_folder(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    click(window, MouseButton::Left, SIDEBAR_PARENT_FOLDER, cx)?;
    settle(window, cx)
}

fn open_parent_menu(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<()> {
    click(window, MouseButton::Right, SIDEBAR_PARENT_FOLDER, cx)?;
    settle(window, cx)
}

fn group_animal_folders(temp_dir: &Path) -> Outcome<()> {
    let folder = Location::temporary(temp_dir)
        .known_path()
        .ok_or("the library was created")?;
    let mut library = Library::open(&folder, Author::screen(APP))?;
    let animals = library.create_folder("Animals", None)?;
    for folder in Reader::open(&folder)?.folders()? {
        if matches!(folder.name.as_str(), "cat" | "bird") {
            library.move_folder(folder.id, Some(animals))?;
        }
    }
    Ok(())
}

fn capture_folders(temp_dir: &Path, output: &str) -> Outcome<()> {
    group_animal_folders(temp_dir)?;
    let mut cx = headless()?;
    let (_, width, height) = WINDOW_SIZES[0];
    for (mode, name) in COLOR_MODES {
        let mut capture =
            |scene: &str,
             arrange: &dyn Fn(AnyWindowHandle, &mut HeadlessAppContext) -> Outcome<()>|
             -> Outcome<()> {
                let window = open_window(temp_dir, (width, height), &mut cx)?;
                cx.update(|cx| set_color_mode(cx, mode));
                settle(window, &mut cx)?;
                open_parent_folder(window, &mut cx)?;
                arrange(window, &mut cx)?;
                cx.capture_screenshot(window)?
                    .save(format!("{output}-{scene}-{name}.png"))?;
                Ok(())
            };
        capture("folder-menu", &open_parent_menu)?;
        capture("folder-new", &|window, cx| {
            open_parent_menu(window, cx)?;
            let create = menu_row(SIDEBAR_PARENT_FOLDER, 0, 0.0);
            click(window, MouseButton::Left, create, cx)?;
            settle(window, cx)
        })?;
        capture("folder-delete", &|window, cx| {
            open_parent_menu(window, cx)?;
            let delete = menu_row(SIDEBAR_PARENT_FOLDER, 3, 1.0);
            click(window, MouseButton::Left, delete, cx)?;
            settle(window, cx)
        })?;
        capture("folder-add", &|window, cx| {
            click(window, MouseButton::Right, FIRST_PHOTO, cx)?;
            settle(window, cx)?;
            let add = menu_row(FIRST_PHOTO, 0, 0.0);
            click(window, MouseButton::Left, add, cx)?;
            settle(window, cx)
        })?;
    }
    Ok(())
}

const VIEW_SWITCHES: [(&str, f32); 3] = [("mosaic", 146.0), ("grid", 118.0), ("list", 90.0)];

fn capture_views(temp_dir: &Path, output: &str) -> Outcome<()> {
    let mut cx = headless()?;
    for (size, width, height) in &WINDOW_SIZES[..2] {
        for (mode, name) in COLOR_MODES {
            let window = open_window(temp_dir, (*width, *height), &mut cx)?;
            cx.update(|cx| set_color_mode(cx, mode));
            settle(window, &mut cx)?;
            let inspector = if *size == "wide" { 256.0 } else { 0.0 };
            for (view, from_right) in VIEW_SWITCHES {
                let button = point(px(width - inspector - from_right - 80.0), px(30.0));
                click(window, MouseButton::Left, button, &mut cx)?;
                settle(window, &mut cx)?;
                let left = if *size == "wide" { 300.0 } else { 100.0 };
                click(
                    window,
                    MouseButton::Left,
                    point(px(left), px(240.0)),
                    &mut cx,
                )?;
                settle(window, &mut cx)?;
                cx.capture_screenshot(window)?
                    .save(format!("{output}-{view}-{size}-{name}.png"))?;
            }
        }
    }
    Ok(())
}

fn press(window: AnyWindowHandle, key: &'static str, cx: &mut HeadlessAppContext) -> Outcome<()> {
    let keystroke = Keystroke::parse(key)?;
    cx.update_window(window, |_, window, cx| {
        window.dispatch_keystroke(keystroke, cx);
    })?;
    settle(window, cx)
}

fn capture_open_item(temp_dir: &Path, output: &str) -> Outcome<()> {
    let mut cx = headless()?;
    for (size, width, height) in WINDOW_SIZES {
        for (mode, name) in COLOR_MODES {
            let window = open_window(temp_dir, (width, height), &mut cx)?;
            cx.update(|cx| set_color_mode(cx, mode));
            settle(window, &mut cx)?;
            click(window, MouseButton::Left, FIRST_PHOTO, &mut cx)?;
            press(window, "enter", &mut cx)?;
            cx.capture_screenshot(window)?
                .save(format!("{output}-open-{size}-{name}.png"))?;
            let middle = point(px(width / 2.0), px(height / 2.0));
            click(window, MouseButton::Right, middle, &mut cx)?;
            cx.capture_screenshot(window)?
                .save(format!("{output}-open-menu-{size}-{name}.png"))?;
        }
    }
    Ok(())
}

fn with_sample(temp_dir: &Path) -> Outcome<()> {
    let location = Location::temporary(temp_dir);
    if location.known_path().is_none() {
        let author = Author::terminal(APP);
        create_sample(&location.create()?, author, SAMPLE_ITEMS, &|_, _| {})?;
    }
    Ok(())
}

fn main() -> Outcome<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let temp_dir = tempfile::tempdir()?;
    match arguments.as_slice() {
        [output] => capture(temp_dir.path(), output),
        [output, "--empty"] => {
            Location::temporary(temp_dir.path()).create()?;
            capture(temp_dir.path(), output)
        }
        [output, "--sample", sample] => {
            with_sample(sample.as_ref())?;
            capture(sample.as_ref(), output)
        }
        [output, "--sample", sample, "import"] => {
            with_sample(sample.as_ref())?;
            capture_import(sample.as_ref(), output)
        }
        [output, "--sample", sample, "left-out"] => {
            with_sample(sample.as_ref())?;
            capture_left_out(sample.as_ref(), output)
        }
        [output, "--sample", sample, "trash"] => {
            with_sample(sample.as_ref())?;
            capture_trash(sample.as_ref(), output)
        }
        [output, "--sample", sample, "folders"] => {
            with_sample(sample.as_ref())?;
            capture_folders(sample.as_ref(), output)
        }
        [output, "--sample", sample, "views"] => {
            with_sample(sample.as_ref())?;
            capture_views(sample.as_ref(), output)
        }
        [output, "--sample", sample, "open"] => {
            with_sample(sample.as_ref())?;
            capture_open_item(sample.as_ref(), output)
        }
        [output, "--sample", sample, "paste"] => {
            with_sample(sample.as_ref())?;
            capture_paste(sample.as_ref(), output)
        }
        [output, photos] => {
            add_photos(photos.as_ref(), temp_dir.path())?;
            capture(temp_dir.path(), output)
        }
        _ => Err(
            "usage: photo OUTPUT [PHOTOS | --empty | --sample FOLDER [import | left-out | trash | folders | paste | open]]"
                .into(),
        ),
    }
}
