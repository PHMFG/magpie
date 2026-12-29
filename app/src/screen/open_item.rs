use gpui::{
    AppContext, ClickEvent, Context, Div, Entity, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Styled, Task, Window, div,
    prelude::FluentBuilder, px,
};
use rookery::cli::format_number;
use rookery::store::{Reader, Sequence};
use rookery::tokens::{space, text};
use rookery::ui::{
    Backdrop, Breakpoint, EmptyState, Icon, IconButton, ImageViewer, Label, Photo, Selection,
    ThemeExt, TileSource, ViewerEvent, WindowFrame, actions,
};

use super::{Screen, ScreenState};
use crate::original::open_original;
use crate::snapshot::Snapshot;
use crate::window::{darken, follow_macos};

const ZOOM_SLIDER_WIDTH: f32 = 96.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picture {
    Shown,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenItem {
    sequence: Sequence,
    index: usize,
    picture: Picture,
}

pub fn create_viewer(cx: &mut Context<Screen>) -> Entity<ImageViewer> {
    let viewer = cx.new(ImageViewer::new);
    cx.observe(&viewer, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&viewer, |screen, _, event, cx| {
        if matches!(event, ViewerEvent::FailedToOpen)
            && let Some(open_item) = &mut screen.open_item
        {
            open_item.picture = Picture::Missing;
            cx.notify();
        }
    })
    .detach();
    viewer
}

impl Screen {
    pub(super) fn open(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_before_open = self.selected(cx);
        self.show_item(index, cx);
        if self.open_item.is_some() {
            darken(cx);
            self.viewer.focus_handle(cx).focus(window, cx);
        }
    }

    fn show_item(&mut self, index: usize, cx: &mut Context<Self>) {
        let ScreenState::Open(snapshot) = &self.state else {
            return;
        };
        let Some(sequence) = snapshot.list.sequence(index) else {
            return;
        };
        let list = snapshot.list.clone();
        self.open_item = Some(OpenItem {
            sequence,
            index,
            picture: Picture::Shown,
        });
        self.name_task = Task::ready(());
        self.mosaic.update(cx, |mosaic, cx| {
            mosaic.set_selection(Selection::only(index), cx);
        });
        cx.notify();
        if let Some(photo) = self.mosaic.read(cx).photo(index) {
            return self.show_photo(photo, sequence, cx);
        }
        self.viewer.update(cx, |viewer, cx| viewer.clear(cx));
        let (folder, names) = (self.library_folder.clone(), self.names.clone());
        let naming = cx.background_spawn(async move {
            let reader = Reader::open(&*folder?).ok()?;
            names.learn(&reader, sequence).ok()
        });
        self.name_task = cx.spawn(async move |screen, cx| {
            let _the_photo_opens_even_without_a_name = naming.await;
            let _window_closed = screen.update(cx, |screen, cx| {
                screen.show_photo(list.photo(index), sequence, cx);
            });
        });
    }

    fn show_photo(&mut self, photo: Photo, sequence: Sequence, cx: &mut Context<Self>) {
        let Some(folder) = self.library_folder.clone() else {
            return;
        };
        let load = move || Some(open_original(&folder, sequence)?.image);
        self.viewer
            .update(cx, |viewer, cx| viewer.show(photo, load, cx));
    }

    fn close_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_selection(cx);
        self.leave_item(cx);
        self.mosaic.focus_handle(cx).focus(window, cx);
    }

    fn restore_selection(&mut self, cx: &mut Context<Self>) {
        let before = std::mem::take(&mut self.selected_before_open);
        let (Some(open_item), ScreenState::Open(snapshot)) = (self.open_item, &self.state) else {
            return;
        };
        if before.contains(&open_item.sequence) {
            let selection = snapshot.list.selection_of(&before);
            self.mosaic
                .update(cx, |mosaic, cx| mosaic.set_selection(selection, cx));
        }
    }

    pub(super) fn leave_item(&mut self, cx: &mut Context<Self>) {
        let Some(OpenItem { index, .. }) = self.open_item.take() else {
            return;
        };
        self.name_task = Task::ready(());
        self.viewer.update(cx, |viewer, cx| viewer.clear(cx));
        self.mosaic
            .update(cx, |mosaic, cx| mosaic.reveal(index, cx));
        follow_macos(cx);
        cx.notify();
    }

    pub(super) fn follow_open_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ScreenState::Open(snapshot) = &self.state else {
            return self.leave_item(cx);
        };
        let Some(open_item) = &mut self.open_item else {
            return;
        };
        match snapshot.list.position(open_item.sequence) {
            Some(index) => open_item.index = index,
            None => {
                let Some(last) = snapshot.list.count().checked_sub(1) else {
                    return self.leave_item(cx);
                };
                let index = open_item.index.min(last);
                if self.menu.read(cx).is_open() {
                    self.menu.update(cx, |menu, cx| menu.close(window, cx));
                }
                self.show_item(index, cx);
            }
        }
    }

    fn step_with_arrows(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(OpenItem { index, .. }) = self.open_item else {
            return;
        };
        let next = match event.keystroke.key.as_str() {
            "left" => index.checked_sub(1),
            "right" => Some(index + 1),
            _ => return,
        };
        if event.keystroke.modifiers.modified() {
            return;
        }
        cx.stop_propagation();
        if let Some(next) = next {
            self.show_item(next, cx);
        }
    }

    pub(super) fn with_open_item_keys(&self, screen: Div, cx: &mut Context<Self>) -> Div {
        if self.open_item.is_none() {
            return screen;
        }
        screen
            .on_key_down(cx.listener(Self::step_with_arrows))
            .on_action(cx.listener(|screen, _: &actions::Close, window, cx| {
                screen.close_item(window, cx);
            }))
    }

    pub(super) fn open_item_view(
        &self,
        open_item: OpenItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let missing = EmptyState::new(
            Icon::Image,
            "No picture to show",
            "Magpie could not open a picture of this file.",
        );
        div()
            .relative()
            .size_full()
            .p(px(space::S8))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|screen, click: &MouseDownEvent, window, cx| {
                    screen.open_menu(click.position, window, cx);
                }),
            )
            .child(self.viewer.clone())
            .when(open_item.picture == Picture::Missing, |view| {
                view.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .justify_center()
                        .child(Backdrop::new(|theme| theme.background.panel))
                        .child(missing),
                )
            })
    }

    pub(super) fn with_open_item_tools(
        &self,
        frame: WindowFrame,
        open_item: OpenItem,
        snapshot: &Snapshot,
        breakpoint: Breakpoint,
        cx: &mut Context<Self>,
    ) -> WindowFrame {
        let frame = frame
            .tool(back_button(cx))
            .tool(title(open_item, snapshot, cx));
        let frame = match breakpoint {
            Breakpoint::Compact => frame,
            _ => frame.tool(
                div()
                    .flex_none()
                    .w(px(ZOOM_SLIDER_WIDTH))
                    .child(ImageViewer::zoom_slider(&self.viewer, cx)),
            ),
        };
        frame.tool(actions_button(cx))
    }
}

fn actions_button(cx: &mut Context<Screen>) -> IconButton {
    IconButton::new("item-actions", Icon::Options, "Item actions").on_click(cx.listener(
        |screen, click: &ClickEvent, window, cx| screen.open_menu(click.position(), window, cx),
    ))
}

fn back_button(cx: &mut Context<Screen>) -> IconButton {
    IconButton::new("back", Icon::Left, "Back to the items")
        .shortcut("Esc")
        .on_click(cx.listener(|screen, _, window, cx| screen.close_item(window, cx)))
}

fn title(
    open_item: OpenItem,
    snapshot: &Snapshot,
    cx: &mut Context<Screen>,
) -> impl IntoElement + use<> {
    let position = format!(
        "{} of {}",
        format_number(open_item.index + 1),
        format_number(snapshot.list.count())
    );
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_baseline()
        .gap(px(space::S8))
        .px(px(space::S8))
        .child(Label::new(snapshot.list.name(open_item.index), text::TITLE_SMALL).truncated())
        .child(
            div()
                .flex_none()
                .child(Label::new(position, text::LABEL_SMALL).color(cx.theme().text.weak)),
        )
}
