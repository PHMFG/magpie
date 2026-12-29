use gpui::{
    App, AppContext, Bounds, Entity, KeyBinding, Menu, MenuItem, Size, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, point, px, size,
};
use rookery::tokens::ColorMode;
use rookery::ui::{Appearance, Stage, actions, follow_system, init, set_appearance, set_glyph};

use crate::brand::{FRAME_GLYPH, MAGPIE};
use crate::location::{APP, Location};
use crate::screen::{Screen, Watch};

const INITIAL_SIZE: Size<f32> = Size {
    width: 1440.0,
    height: 900.0,
};
const MIN_SIZE: Size<f32> = Size {
    width: 344.0,
    height: 480.0,
};
const WINDOW_BUTTONS: (f32, f32) = (16.0, 15.0);

pub const ITEMS_CONTEXT: &str = "Items";

actions!(
    magpie,
    [
        AddToFolder,
        Quit,
        ChooseFolder,
        CloseWindow,
        ImportFiles,
        MoveToTrash,
        NewFolder,
        ShowLeftOut
    ]
);

pub fn prepare(mode: ColorMode, cx: &mut App) -> gpui::Result<()> {
    init(cx, MAGPIE, mode)?;
    set_glyph(cx, FRAME_GLYPH);
    Ok(())
}

pub fn darken(cx: &mut App) {
    set_appearance(cx, Appearance::Dark);
}

pub fn follow_macos(cx: &mut App) {
    set_appearance(cx, Appearance::System);
}

pub fn open(location: Location, watch: Watch, cx: &mut App) {
    prepare(ColorMode::Light, cx).expect("the fonts come with the package");
    follow_macos(cx);
    install_menu(cx);
    let opening = cx.open_window(options(cx), move |window, cx| {
        follow_system(window, cx);
        root(location, watch, window, cx)
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{error}");
                cx.quit();
            }
        });
    })
    .detach();
}

pub fn root(location: Location, watch: Watch, window: &mut Window, cx: &mut App) -> Entity<Stage> {
    let screen = cx.new(|cx| Screen::new(location, watch, window, cx));
    cx.new(|cx| Stage::new(screen, window, cx))
}

fn options(cx: &App) -> WindowOptions {
    let (left, top) = WINDOW_BUTTONS;
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_SIZE.width), px(INITIAL_SIZE.height)),
            cx,
        ))),
        window_min_size: Some(size(px(MIN_SIZE.width), px(MIN_SIZE.height))),
        titlebar: Some(TitlebarOptions {
            title: Some(APP.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(left), px(top))),
        }),
        ..WindowOptions::default()
    }
}

fn install_menu(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &CloseWindow, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-shift-i", ImportFiles, None),
        KeyBinding::new("cmd-v", actions::PasteText, None),
        KeyBinding::new("cmd-shift-n", NewFolder, None),
        KeyBinding::new("cmd-backspace", MoveToTrash, Some(ITEMS_CONTEXT)),
        KeyBinding::new("backspace", MoveToTrash, Some(ITEMS_CONTEXT)),
        KeyBinding::new("delete", MoveToTrash, Some(ITEMS_CONTEXT)),
        KeyBinding::new("f", ChooseFolder, Some(ITEMS_CONTEXT)),
    ]);
    cx.set_menus([
        Menu::new(APP).items([MenuItem::action("Quit Magpie", Quit)]),
        Menu::new("File").items([
            MenuItem::action("New folder", NewFolder),
            MenuItem::action("Import…", ImportFiles),
            MenuItem::action("What was left out", ShowLeftOut),
            MenuItem::separator(),
            MenuItem::action("Close window", CloseWindow),
        ]),
        Menu::new("Edit").items([MenuItem::action("Paste", actions::PasteText)]),
        Menu::new("Item").items([
            MenuItem::action("Add to folder…", AddToFolder),
            MenuItem::separator(),
            MenuItem::action("Move to Trash", MoveToTrash),
        ]),
    ]);
}
