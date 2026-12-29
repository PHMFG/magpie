use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext, Context, PathPromptOptions, Task, Window};
use rookery::store::{Error, Library, Reader};
use rookery::ui::Notice;

use super::{Screen, ScreenState, Watch};
use crate::location::{Location, author};
use crate::snapshot::{Counts, Snapshot};
use crate::trash::empty_expired;

const WAIT_LIMIT: Duration = Duration::from_secs(60);

impl Screen {
    pub(super) fn open_with(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        open: impl FnOnce(&Location) -> Result<Option<PathBuf>, Error> + Send + 'static,
    ) {
        self.close();
        self.leave_item(cx);
        let (location, place, names) = (self.location.clone(), self.place, self.names.clone());
        let opening = cx.background_spawn(async move {
            let Some(folder) = open(&location)? else {
                return Ok(None);
            };
            let snapshot = Snapshot::read(&folder, place, names)?;
            Ok(Some((folder, snapshot)))
        });
        self.read_task = cx.spawn_in(window, async move |screen, cx| {
            let opened = opening.await;
            let _window_closed = screen.update_in(cx, |screen, window, cx| match opened {
                Ok(Some((folder, snapshot))) => {
                    screen.show_snapshot(snapshot, window, cx);
                    screen.start(folder.into(), window, cx);
                }
                Ok(None) => screen.set_state(ScreenState::FirstRun, cx),
                Err(error) => screen.set_state(ScreenState::Stopped(error), cx),
            });
        });
    }

    fn close(&mut self) {
        self.library_folder = None;
        self.names = Arc::default();
        self.chosen_views.clear();
        self.counts = None;
        self.count_task = Task::ready(());
        self.watch_task = Task::ready(());
    }

    fn start(&mut self, folder: Arc<Path>, window: &mut Window, cx: &mut Context<Self>) {
        self.library_folder = Some(folder.clone());
        self.recount(cx);
        self.run_daily_care(folder.clone(), window, cx);
        if self.watch == Watch::On {
            self.watch_library(folder, window, cx);
        }
        self.receive_waiting(window, cx);
    }

    fn run_daily_care(&self, folder: Arc<Path>, window: &mut Window, cx: &mut Context<Self>) {
        let care = cx.background_spawn(async move { back_up_and_clean(&folder) });
        cx.spawn_in(window, async move |screen, cx| {
            if let Err(message) = care.await {
                let _window_closed = screen.update_in(cx, |screen, window, cx| {
                    screen.show_notice(Notice::error(message), window, cx);
                });
            }
        })
        .detach();
    }

    fn watch_library(&mut self, folder: Arc<Path>, window: &mut Window, cx: &mut Context<Self>) {
        let opening = cx.background_spawn(async move { Reader::open(&*folder)?.watcher() });
        self.watch_task = cx.spawn_in(window, async move |screen, cx| {
            let mut watcher = opening.await;
            while let Ok(mut active) = watcher {
                let wait = cx.background_spawn(async move {
                    let changed = active.wait(WAIT_LIMIT);
                    (changed, active)
                });
                let (changed, returned) = wait.await;
                let updated = screen.update_in(cx, |screen, window, cx| {
                    if matches!(changed, Ok(true)) {
                        screen.show_changes(window, cx);
                    }
                });
                if updated.is_err() {
                    return;
                }
                watcher = changed.map(|_| returned);
            }
        });
    }

    pub(super) fn recount(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.library_folder.clone() else {
            return;
        };
        let counting = cx.background_spawn(async move { Counts::read(&folder) });
        self.count_task = cx.spawn(async move |screen, cx| {
            let counted = counting.await;
            let _window_closed = screen.update(cx, |screen, cx| match counted {
                Ok(counts) => {
                    screen.counts = Some(counts);
                    cx.notify();
                }
                Err(error) => screen.set_state(ScreenState::Stopped(error), cx),
            });
        });
    }

    pub(super) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_place(window, cx);
        self.recount(cx);
    }

    pub(super) fn read_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.library_folder.clone() else {
            return;
        };
        let (place, names) = (self.place, self.names.clone());
        let reading = cx.background_spawn(async move { Snapshot::read(&folder, place, names) });
        self.read_task = cx.spawn_in(window, async move |screen, cx| {
            let read_result = reading.await;
            let _window_closed = screen.update_in(cx, |screen, window, cx| match read_result {
                Ok(snapshot) => screen.show_snapshot(snapshot, window, cx),
                Err(error) => screen.set_state(ScreenState::Stopped(error), cx),
            });
        });
    }

    fn show_snapshot(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let leaving = std::mem::take(&mut self.leaving);
        let new = snapshot.list.clone();
        match &self.state {
            ScreenState::Open(before) if before.place == snapshot.place => {
                if before.seen == snapshot.seen {
                    return;
                }
                let removed = before.list.selection_of(&leaving);
                let only_they_left = before.list.lost_only(&leaving, &new);
                let selected = before
                    .list
                    .selected_sequences(self.mosaic.read(cx).selection());
                self.mosaic.update(cx, |mosaic, cx| {
                    if only_they_left && !removed.is_empty() {
                        mosaic.remove(&removed, new, cx);
                    } else {
                        let selection = new.selection_of(&selected);
                        mosaic.set_source(new, window, cx);
                        mosaic.set_selection(selection, cx);
                    }
                });
            }
            _ => {
                self.leave_item(cx);
                let view = self.view_of(&snapshot);
                self.mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_view(view, cx);
                    mosaic.set_source(new, window, cx);
                    mosaic.scroll_to(0.0, cx);
                });
            }
        }
        self.place = snapshot.place;
        self.set_state(ScreenState::Open(Box::new(snapshot)), cx);
        self.follow_open_item(window, cx);
        self.focus_photos_if_free(window, cx);
    }

    pub(super) fn create_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_with(window, cx, |location| location.create().map(Some));
    }

    pub(super) fn locate_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open library".into()),
        });
        cx.spawn_in(window, async move |screen, cx| {
            let Ok(Ok(Some(folders))) = choice.await else {
                return;
            };
            let Some(folder) = folders.into_iter().next() else {
                return;
            };
            let _window_closed = screen.update_in(cx, |screen, window, cx| {
                screen.open_with(window, cx, move |location| {
                    location.switch_to(&folder).map(Some)
                });
            });
        })
        .detach();
    }
}

fn back_up_and_clean(folder: &Path) -> Result<(), String> {
    let backup_failed = |error| format!("Today's backup was not made: {error}");
    let mut library = Library::open(folder, author()).map_err(backup_failed)?;
    library.back_up_today().map_err(backup_failed)?;
    empty_expired(&mut library)
        .map(|_| ())
        .map_err(|error| format!("Trash was not cleaned up: {error}"))
}
