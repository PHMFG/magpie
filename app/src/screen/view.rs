use gpui::{Context, Window};
use rookery::ui::{Notice, ViewMode};

use super::Screen;
use crate::snapshot::Snapshot;
use crate::views;

impl Screen {
    pub(super) fn change_view(
        &mut self,
        view: ViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mosaic.update(cx, |mosaic, cx| {
            let in_sight = mosaic
                .selection()
                .indices()
                .find(|index| mosaic.photo(*index).is_some());
            mosaic.set_view(view, cx);
            if let Some(index) = in_sight {
                mosaic.reveal(index, cx);
            }
        });
        cx.notify();
        let place = self.place;
        self.chosen_views.insert(place, view);
        self.queue_write(
            window,
            cx,
            move |library| views::remember(library, place, view),
            |screen, kept, window, cx| {
                if let Err(error) = kept {
                    screen.show_notice(Notice::error(error.to_string()), window, cx);
                }
            },
        );
    }

    pub(super) fn view_of(&self, snapshot: &Snapshot) -> ViewMode {
        let chosen = self.chosen_views.get(&snapshot.place).copied();
        chosen.unwrap_or(snapshot.view)
    }
}
