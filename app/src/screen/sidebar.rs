use std::path::PathBuf;

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Styled, div, px,
};
use rookery::cli::{escrever_bytes, escrever_numero};
use rookery::tokens::{space, text};
use rookery::ui::{
    DraggedItems, GroupTitle, Host, Icon, IconButton, Label, NavItem, Plate, SidebarLevel, State,
    ThemeExt, WindowFrame,
};

use super::Screen;
use crate::location::APP;
use crate::place::Place;
use crate::snapshot::{Counts, Snapshot};

pub fn plate(cx: &mut Context<Screen>) -> Plate {
    Plate::new(APP).action(
        IconButton::new("barra", Icon::Sidebar, "Esconder a barra")
            .on(Host::Plate)
            .on_click(cx.listener(|screen, _, window, cx| screen.toggle_sidebar(window, cx))),
    )
}

const PLACES: [(Place, Icon, &str); 5] = [
    (Place::All, Icon::Library, "Tudo"),
    (Place::Inbox, Icon::Inbox, "Entrada"),
    (Place::Recent, Icon::Recent, "Recentes"),
    (Place::Untagged, Icon::Tag, "Sem etiqueta"),
    (Place::Trash, Icon::Trash, "Lixeira"),
];

pub fn fill(
    frame: WindowFrame,
    snapshot: &Snapshot,
    counts: Option<&Counts>,
    entry: &FocusHandle,
    cx: &mut Context<Screen>,
) -> WindowFrame {
    let title = folders_title(cx);
    let link = |item: NavItem, place: Place| {
        let item = item
            .state(State::from(place == snapshot.place))
            .on_click(cx.listener(move |screen, _, window, cx| screen.go_to(place, window, cx)));
        let item = match place {
            Place::Trash => item
                .on_receive(cx.listener(|screen, _: &DraggedItems, window, cx| {
                    screen.trash_selected(window, cx);
                }))
                .on_drop(cx.listener(|screen, _: &[PathBuf], window, cx| {
                    screen.refuse_in_trash(window, cx);
                })),
            _ => item.on_drop(cx.listener(move |screen, dropped: &[PathBuf], window, cx| {
                screen.bring_in(dropped.to_vec(), place.folder_id(), window, cx);
            })),
        };
        let item = match place {
            Place::Folder(folder) => {
                item.on_receive(cx.listener(move |screen, _: &DraggedItems, window, cx| {
                    screen.receive_into_folder(folder, window, cx);
                }))
            }
            _ => item,
        };
        match counts.and_then(|counts| counts.of_place(place)) {
            Some(items) => item.count(escrever_numero(items)),
            None => item,
        }
    };
    let frame = frame.in_sidebar(div().absolute().track_focus(entry));
    let mut frame = PLACES
        .into_iter()
        .fold(frame, |frame, (place, icon, name)| {
            frame.in_sidebar(link(NavItem::new(name, icon, name), place))
        });
    frame = frame.in_sidebar(title);
    for row in snapshot.folders.rows() {
        let folder = row.id;
        let level = match row.depth {
            0 => SidebarLevel::First,
            _ => SidebarLevel::Second,
        };
        let item = NavItem::new(folder.to_string(), Icon::Folder, row.name.clone()).level(level);
        let open_menu = cx.listener(move |screen, clique: &MouseDownEvent, window, cx| {
            screen.open_folder_menu(folder, clique.position, window, cx);
        });
        frame = frame.in_sidebar(
            div()
                .flex_none()
                .on_mouse_down(MouseButton::Right, open_menu)
                .child(link(item, Place::Folder(folder))),
        );
    }
    let frame = frame.in_sidebar(div().flex_1());
    match counts {
        Some(counts) => frame.in_sidebar(footer(counts.bytes, cx)),
        None => frame,
    }
}

fn folders_title(cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let create = IconButton::new("nova-pasta", Icon::Plus, "Nova pasta")
        .shortcut("⇧⌘N")
        .on(Host::Chrome)
        .on_click(cx.listener(|screen, _, window, cx| screen.create_folder(window, cx)));
    div()
        .flex()
        .items_center()
        .justify_between()
        .pt(px(space::S8))
        .child(GroupTitle::new("Pastas").on(Host::Chrome))
        .child(create)
}

fn footer(bytes: u64, cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let chrome = cx.theme().chrome;
    div()
        .flex()
        .flex_col()
        .px(px(space::S8))
        .child(Label::new("Tudo neste Mac", text::LABEL_MEDIUM).color(chrome.text))
        .child(Label::new(escrever_bytes(bytes), text::LABEL_SMALL).color(chrome.text_medium))
}
