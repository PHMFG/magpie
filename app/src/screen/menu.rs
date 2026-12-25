use gpui::{App, Context, Pixels, Point, Window};
use rookery::ui::{Icon, Intent, MenuCommand, MenuEntry};

use super::Screen;
use super::trash::{MOVE_TO_TRASH, PUT_BACK};
use crate::place::Place;

impl Screen {
    pub(super) fn open_menu(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = if self.place == Place::Trash {
            let bring_in = MenuCommand::new(PUT_BACK)
                .icon(Icon::Undo)
                .on_choose(on_screen(cx, Self::put_back_selected));
            vec![bring_in.into()]
        } else {
            let move_items = MenuCommand::new(MOVE_TO_TRASH)
                .icon(Icon::Trash)
                .shortcut("⌫")
                .intent(Intent::Destructive)
                .on_choose(on_screen(cx, Self::trash_selected));
            let mut entries = self.folder_entries(cx);
            entries.extend([MenuEntry::Divider, move_items.into()]);
            entries
        };
        self.show_menu(entries, point, window, cx);
    }

    pub(super) fn show_menu(
        &mut self,
        entries: Vec<MenuEntry>,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu.update(cx, |menu, cx| {
            menu.set_entries(entries, cx);
            menu.open_at(point, window, cx);
        });
    }
}

pub fn on_screen(
    cx: &Context<Screen>,
    action: impl Fn(&mut Screen, &mut Window, &mut Context<Screen>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let screen = cx.weak_entity();
    move |window, cx| {
        let _screen_closed = screen.update(cx, |screen, cx| action(screen, window, cx));
    }
}
