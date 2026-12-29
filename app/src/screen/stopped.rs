use gpui::{Context, IntoElement, ParentElement, Styled, Window, div, px};
use rookery::store::Error;
use rookery::tokens::space;
use rookery::ui::{Button, Emphasis, EmptyState, Icon};

use super::{OPENING, Screen, ScreenState};
use crate::location::Location;

impl Screen {
    fn try_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_state(ScreenState::Opening, cx);
        self.mosaic
            .update(cx, |mosaic, cx| mosaic.show_waiting(OPENING, cx));
        self.open_with(window, cx, Location::open);
    }
}

pub fn explain(error: &Error, cx: &mut Context<Screen>) -> impl IntoElement {
    let try_again = Button::new("try-again", "Try again")
        .emphasis(Emphasis::Primary)
        .on_click(cx.listener(|screen, _, window, cx| screen.try_again(window, cx)));
    let locate = Button::new("locate", "Find the library")
        .on_click(cx.listener(|screen, _, window, cx| screen.locate_library(window, cx)));
    EmptyState::new(Icon::Alert, error.what_happened(), error.next_step()).action(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(space::S8))
            .child(try_again)
            .child(locate),
    )
}
