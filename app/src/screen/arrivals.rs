use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, AsyncWindowContext, Context, DispatchPhase, DragMoveEvent,
    ExternalPaths, InteractiveElement, IntoElement, MouseUpEvent, ParentElement, PathPromptOptions,
    PlatformInput, Styled, Task, WeakEntity, Window, canvas, div,
};
use rookery::cli::escrever_numero;
use rookery::store::{FolderId, Library};
use rookery::ui::{Button, DropArea, Emphasis, EmptyState, Icon, IconButton, Notice};

use super::left_out::{ImportEnd, Report};
use super::{Screen, ScreenState};
use crate::import::{Import, LeftOut};
use crate::location::author;
use crate::paste::PastedImage;
use crate::place::Place;

const NOTICE_WAIT: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportState {
    Idle,
    Running,
    Stopping,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDrag {
    Idle,
    Files(Vec<PathBuf>),
}

impl FileDrag {
    fn carries(&self, paths: &[PathBuf]) -> bool {
        matches!(self, Self::Files(moved) if moved == paths)
    }
}

pub enum Arrival {
    Files(Vec<PathBuf>),
    Image(PastedImage),
}

impl Screen {
    pub(super) fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let destination = self.place.folder_id();
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some("Guardar".into()),
        });
        cx.spawn_in(window, async move |screen, cx| {
            let Ok(Ok(Some(sources))) = choice.await else {
                return;
            };
            let _window_closed = screen.update_in(cx, |screen, window, cx| {
                screen.bring_in(sources, destination, window, cx);
            });
        })
        .detach();
    }

    pub(super) fn bring_in(
        &mut self,
        sources: Vec<PathBuf>,
        destination: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.receive(Arrival::Files(sources), destination, window, cx);
    }

    pub(super) fn receive(
        &mut self,
        arrival: Arrival,
        destination: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.place == Place::Trash {
            self.go_to(destination.map_or(Place::Inbox, Place::Folder), window, cx);
        }
        match (&self.library_folder, &self.state) {
            (Some(folder), _) => match arrival {
                Arrival::Files(sources) => {
                    self.import(folder.clone(), sources, destination, window, cx);
                }
                Arrival::Image(image) => self.add_pasted(image, destination, window, cx),
            },
            (None, ScreenState::Stopped(_)) => {
                let notice = Notice::error("Abra a biblioteca antes de guardar arquivos.");
                self.show_notice(notice, window, cx);
            }
            (None, ScreenState::FirstRun) => {
                self.waiting_for_library.push(arrival);
                self.create_library(window, cx);
            }
            (None, _) => self.waiting_for_library.push(arrival),
        }
    }

    pub(super) fn receive_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for arrival in std::mem::take(&mut self.waiting_for_library) {
            self.receive(arrival, None, window, cx);
        }
    }

    fn import(
        &mut self,
        folder: Arc<Path>,
        sources: Vec<PathBuf>,
        destination: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = std::mem::replace(&mut self.import_task, Task::ready(()));
        self.import_task = cx.spawn_in(window, async move |screen, cx| {
            previous.await;
            let opening = cx.background_spawn(async move {
                Library::open(&*folder, author())
                    .and_then(|library| Import::new(library, &sources, destination))
                    .map_err(|error| (error, sources))
            });
            let _window_closed = match opening.await {
                Ok(import) => run_import(&screen, import, cx).await,
                Err((error, sources)) => screen.update_in(cx, |screen, window, cx| {
                    screen.show_notice(Notice::error(error.to_string()), window, cx);
                    let left_out = sources.into_iter().map(LeftOut::not_reached).collect();
                    let report = Report::new(left_out, ImportEnd::Blocked(error));
                    screen.show_report(Rc::new(report), window, cx);
                }),
            };
        });
    }

    fn show_progress(
        &mut self,
        import: &Import,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ImportState {
        let (done_count, total) = (import.done_count(), import.total());
        let message = format!(
            "Guardando {} de {}",
            escrever_numero(done_count),
            escrever_numero(total)
        );
        let screen = cx.weak_entity();
        let notice = Notice::progress(message, fraction(done_count, total)).offer(
            "Cancelar",
            move |window, cx| {
                let _screen_closed = screen.update(cx, |screen, cx| screen.cancel(window, cx));
            },
        );
        if self.import_state == ImportState::Running {
            self.show_progress_notice(notice, window, cx);
        }
        self.import_state
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_state = ImportState::Stopping;
        self.show_progress_notice(Notice::new("Parando de guardar."), window, cx);
    }

    fn settle_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_state = ImportState::Idle;
        self.reload(window, cx);
    }

    pub(super) fn show_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_scrolled_down = self.mosaic.read(cx).scroll_offset() > 0.0;
        if self.import_state != ImportState::Idle && is_scrolled_down {
            self.recount(cx);
        } else {
            self.reload(window, cx);
        }
    }

    pub(super) fn detect_files<E: InteractiveElement + ParentElement>(
        element: E,
        cx: &mut Context<Self>,
    ) -> E {
        element
            .on_drag_move::<ExternalPaths>(cx.listener(|screen, drag, window, cx| {
                count_as_mouse(drag, window, cx);
                let paths = drag.drag(cx).paths();
                if !screen.drag.carries(paths) {
                    screen.drag = FileDrag::Files(paths.to_vec());
                    cx.notify();
                }
            }))
            .child(Self::drop_catcher(cx))
    }

    fn drop_catcher(cx: &Context<Self>) -> impl IntoElement + use<> {
        let screen = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let _screen_closed =
                            screen.update(cx, |screen, cx| screen.take_leftover_drag(window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn take_leftover_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drag = std::mem::replace(&mut self.drag, FileDrag::Idle);
        if let FileDrag::Files(paths) = drag
            && cx.stop_active_drag(window)
        {
            self.bring_in(paths, self.remaining_destination(cx), window, cx);
        }
    }

    pub(super) fn check_drag(&mut self, cx: &Context<Self>) {
        if !cx.has_active_drag() {
            self.drag = FileDrag::Idle;
        }
    }

    pub(super) fn drop_area(&self, cx: &mut Context<Self>) -> DropArea {
        let destination = self.place.folder_id();
        DropArea::new("soltar", "Soltar arquivos").on_drop(cx.listener(
            move |screen, paths: &[PathBuf], window, cx| {
                screen.bring_in(paths.to_vec(), destination, window, cx);
            },
        ))
    }

    pub(super) fn mosaic_under_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let overlay = div().absolute().inset_0().child(self.drop_area(cx));
        div()
            .relative()
            .size_full()
            .child(self.items_view())
            .child(overlay)
            .into_any_element()
    }
}

fn count_as_mouse(drag: &DragMoveEvent<ExternalPaths>, window: &mut Window, cx: &mut App) {
    if window.last_input_was_keyboard() {
        let movement = drag.event.clone();
        window.defer(cx, |window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(movement), cx);
        });
    }
}

async fn run_import(
    screen: &WeakEntity<Screen>,
    mut import: Import,
    cx: &mut AsyncWindowContext,
) -> gpui::Result<()> {
    screen.update(cx, |screen, _| screen.import_state = ImportState::Running)?;
    let mut end = ImportEnd::Completed;
    while import.has_more() {
        let import_state = screen.update_in(cx, |screen, window, cx| {
            screen.show_progress(&import, window, cx)
        })?;
        if import_state == ImportState::Stopping {
            end = ImportEnd::Canceled;
            break;
        }
        let step_task = cx.background_spawn(async move {
            let step = import.advance();
            (import, step)
        });
        let (returned, step) = step_task.await;
        import = returned;
        if let Err(error) = step {
            end = ImportEnd::Blocked(error);
            break;
        }
    }
    screen.update_in(cx, Screen::settle_import)?;
    while screen.read_with(cx, Screen::has_other_notice)? {
        cx.background_executor().timer(NOTICE_WAIT).await;
    }
    screen.update_in(cx, |screen, window, cx| {
        screen.finish_import(import, end, window, cx);
    })
}

pub fn import_button(cx: &mut Context<Screen>) -> Button {
    Button::new("importar", "Importar")
        .emphasis(Emphasis::Primary)
        .icon(Icon::Import)
        .on_click(cx.listener(|screen, _, window, cx| screen.choose_files(window, cx)))
}

pub fn import_icon_button(cx: &mut Context<Screen>) -> IconButton {
    IconButton::new("importar", Icon::Import, "Importar")
        .shortcut("⇧⌘I")
        .on_click(cx.listener(|screen, _, window, cx| screen.choose_files(window, cx)))
}

pub fn invitation(cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    EmptyState::new(
        Icon::Import,
        "Nada aqui ainda",
        "Solte arquivos ou pastas na janela.",
    )
    .action(
        Button::new("escolher", "Escolher arquivos")
            .on_click(cx.listener(|screen, _, window, cx| screen.choose_files(window, cx))),
    )
}

fn fraction(done_count: usize, total: usize) -> f32 {
    let per_mille = done_count.saturating_mul(1000) / total.max(1);
    f32::from(u16::try_from(per_mille).unwrap_or(1000)) / 1000.0
}
