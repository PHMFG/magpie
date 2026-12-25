use gpui::{App, AppContext, Context, Window};
use rookery::ui::{Dialog, DialogAnswer};

use super::Screen;

impl Screen {
    pub(super) fn ask(
        &mut self,
        create: impl FnOnce(&mut Context<Dialog>) -> Dialog,
        on_confirm: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_dialog(
            create,
            move |screen, answer, window, cx| {
                if answer == DialogAnswer::Confirmed {
                    on_confirm(screen, window, cx);
                }
            },
            window,
            cx,
        );
    }

    pub(super) fn open_dialog(
        &mut self,
        create: impl FnOnce(&mut Context<Dialog>) -> Dialog,
        on_answer: impl Fn(&mut Self, DialogAnswer, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_asking(cx) {
            return;
        }
        for menu in [&self.menu, &self.folder_menu] {
            menu.update(cx, |menu, cx| menu.close(window, cx));
        }
        let dialog = cx.new(create);
        cx.subscribe_in(&dialog, window, move |screen, _, answer, window, cx| {
            on_answer(screen, *answer, window, cx);
            screen.show_next_list(window, cx);
        })
        .detach();
        dialog.update(cx, |dialog, cx| dialog.open(window, cx));
        self.question = Some(dialog);
        self.question_folder = None;
        cx.notify();
    }

    pub(super) fn is_asking(&self, cx: &App) -> bool {
        self.question
            .as_ref()
            .is_some_and(|dialog| dialog.read(cx).is_open())
    }
}
