use gpui::{AppContext, Context, Task, Window};
use rookery::store::{Error, Library};
use rookery::ui::Notice;

use super::Screen;
use crate::location::author;

impl Screen {
    pub(super) fn write<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Library) -> Result<T, Error> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.queue_write(window, cx, work, |screen, written, window, cx| {
            match written {
                Ok(done) => then(screen, done, window, cx),
                Err(error) => screen.show_notice(Notice::error(error.to_string()), window, cx),
            }
            screen.reload(window, cx);
        });
    }

    pub(super) fn queue_write<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Library) -> Result<T, Error> + Send + 'static,
        then: impl FnOnce(&mut Self, Result<T, Error>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(folder) = self.library_folder.clone() else {
            return;
        };
        let previous = std::mem::replace(&mut self.write_task, Task::ready(()));
        self.write_task = cx.spawn_in(window, async move |screen, cx| {
            previous.await;
            let writing =
                cx.background_spawn(async move { work(&mut Library::open(&*folder, author())?) });
            let written = writing.await;
            let _window_closed = screen.update_in(cx, |screen, window, cx| {
                then(screen, written, window, cx);
            });
        });
    }
}
