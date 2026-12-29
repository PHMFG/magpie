mod arrivals;
mod first_run;
mod folders;
mod inspector;
mod left_out;
mod menu;
mod moved;
mod open_item;
mod paste;
mod question;
mod reading;
mod sidebar;
mod stopped;
mod toolbar;
mod trash;
mod view;
mod writing;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Styled, Task, Window, div, prelude::FluentBuilder,
};
use rookery::store::{Error, FolderId, Sequence};
use rookery::ui::{
    Breakpoint, Captions, ColumnState, Dialog, ImageViewer, Mosaic, MosaicEvent, Notice, Notices,
    Overlay, PopupMenu, ViewMode, WindowFrame, actions,
};

use self::arrivals::{Arrival, FileDrag, ImportState};
use self::left_out::Report;
use self::open_item::OpenItem;
use crate::columns;
use crate::list::NoItems;
use crate::location::Location;
use crate::names::CaptionCache;
use crate::place::Place;
use crate::snapshot::{Counts, Snapshot};
use crate::window::{
    AddToFolder, ChooseFolder, ITEMS_CONTEXT, ImportFiles, MoveToTrash, NewFolder, ShowLeftOut,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    On,
    Off,
}

const OPENING: &str = "Opening the library";

enum ScreenState {
    Opening,
    FirstRun,
    Open(Box<Snapshot>),
    Stopped(Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeKind {
    Progress,
    Other,
}

pub struct Screen {
    location: Arc<Location>,
    library_folder: Option<Arc<Path>>,
    watch: Watch,
    state: ScreenState,
    counts: Option<Counts>,
    place: Place,
    names: Arc<CaptionCache>,
    focus: FocusHandle,
    sidebar_entry: FocusHandle,
    focus_before_sidebar: Option<FocusHandle>,
    mosaic: Entity<Mosaic>,
    chosen_views: HashMap<Place, ViewMode>,
    viewer: Entity<ImageViewer>,
    open_item: Option<OpenItem>,
    selected_before_open: HashSet<Sequence>,
    name_task: Task<()>,
    notices: Entity<Notices>,
    notice_kind: NoticeKind,
    import_task: Task<()>,
    import_state: ImportState,
    waiting_for_library: Vec<Arrival>,
    drag: FileDrag,
    write_task: Task<()>,
    leaving: HashSet<Sequence>,
    question: Option<Entity<Dialog>>,
    question_folder: Option<FolderId>,
    reports: Vec<Rc<Report>>,
    queued_lists: VecDeque<Rc<Report>>,
    menu: Entity<PopupMenu>,
    folder_menu: Entity<PopupMenu>,
    read_task: Task<()>,
    count_task: Task<()>,
    watch_task: Task<()>,
    sidebar: ColumnState,
    overlay: Overlay,
}

impl Screen {
    pub fn new(
        location: Location,
        watch: Watch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mosaic = cx.new(|cx| {
            let mut mosaic = Mosaic::new(Arc::new(NoItems), cx);
            mosaic.show_captions(Captions::Visible, cx);
            mosaic.show_columns(columns::headings(), cx);
            mosaic.set_column_width(toolbar::INITIAL_COLUMN, cx);
            mosaic.show_waiting(OPENING, cx);
            mosaic
        });
        cx.subscribe_in(
            &mosaic,
            window,
            |screen, _, event, window, cx| match event {
                MosaicEvent::SelectionChanged => cx.notify(),
                MosaicEvent::MenuRequested(point) => screen.open_menu(*point, window, cx),
                MosaicEvent::Opened(index) => screen.open(*index, window, cx),
                MosaicEvent::PreviewRequested(_) => {}
            },
        )
        .detach();
        let photos_focus = mosaic.focus_handle(cx);
        cx.on_focus_in(&photos_focus, window, |_, window, cx| {
            cx.defer_in(window, |screen, _, cx| screen.show_photos(cx));
        })
        .detach();
        let sidebar_entry = cx.focus_handle();
        cx.on_focus(&sidebar_entry, window, |_, window, cx| {
            cx.defer_in(window, |_, window, cx| window.focus_next(cx));
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.on_focus_lost(window, |screen, window, cx| {
            screen.focus.focus(window, cx);
            screen.focus_photos_if_free(window, cx);
        })
        .detach();
        let mut screen = Self {
            location: Arc::new(location),
            library_folder: None,
            watch,
            state: ScreenState::Opening,
            counts: None,
            place: Place::All,
            names: Arc::default(),
            focus,
            sidebar_entry,
            focus_before_sidebar: None,
            mosaic,
            chosen_views: HashMap::new(),
            viewer: open_item::create_viewer(cx),
            open_item: None,
            selected_before_open: HashSet::new(),
            name_task: Task::ready(()),
            notices: cx.new(Notices::new),
            notice_kind: NoticeKind::Other,
            import_task: Task::ready(()),
            import_state: ImportState::Idle,
            waiting_for_library: Vec::new(),
            drag: FileDrag::Idle,
            write_task: Task::ready(()),
            leaving: HashSet::new(),
            question: None,
            question_folder: None,
            reports: Vec::new(),
            queued_lists: VecDeque::new(),
            menu: cx.new(|cx| PopupMenu::new("Item actions", [], cx)),
            folder_menu: cx.new(|cx| PopupMenu::new("Folder actions", [], cx)),
            read_task: Task::ready(()),
            count_task: Task::ready(()),
            watch_task: Task::ready(()),
            sidebar: ColumnState::Open,
            overlay: Overlay::Nothing,
        };
        screen.open_with(window, cx, Location::open);
        screen
    }

    fn set_state(&mut self, new: ScreenState, cx: &mut Context<Self>) {
        if !matches!(new, ScreenState::Open(_)) {
            self.leave_item(cx);
        }
        self.state = new;
        cx.notify();
    }

    fn show_notice(&mut self, notice: Notice, window: &mut Window, cx: &mut Context<Self>) {
        self.notice_kind = NoticeKind::Other;
        self.notices
            .update(cx, |notices, cx| notices.show(notice, window, cx));
    }

    fn has_other_notice(&self, cx: &App) -> bool {
        self.notice_kind == NoticeKind::Other && self.notices.read(cx).is_open()
    }

    fn show_progress_notice(
        &mut self,
        notice: Notice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_other_notice(cx) {
            return;
        }
        self.notice_kind = NoticeKind::Progress;
        self.notices
            .update(cx, |notices, cx| notices.show(notice, window, cx));
    }

    fn go_to(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Overlay::Nothing;
        self.leave_item(cx);
        self.place = place;
        self.read_place(window, cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match Breakpoint::from_width(window.viewport_size().width) {
            Breakpoint::Wide | Breakpoint::Medium => self.sidebar = self.sidebar.toggled(),
            Breakpoint::Narrow | Breakpoint::Compact if self.overlay == Overlay::Sidebar => {
                self.collapse(window, cx);
            }
            Breakpoint::Narrow | Breakpoint::Compact => self.open_sidebar_overlay(window, cx),
        }
        cx.notify();
    }

    fn open_sidebar_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Overlay::Sidebar;
        self.focus_before_sidebar = window.focused(cx);
        self.sidebar_entry.focus(window, cx);
    }

    fn collapse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_photo_area_covered(window)
            && let Some(before) = self.focus_before_sidebar.take()
        {
            before.focus(window, cx);
        }
        self.show_photos(cx);
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.state {
            ScreenState::Stopped(error) => stopped::explain(error, cx).into_any_element(),
            ScreenState::Open(snapshot) if snapshot.list.count() == 0 => match snapshot.place {
                Place::Trash => trash::empty_state().into_any_element(),
                _ => self
                    .drop_area(cx)
                    .child(arrivals::invitation(cx))
                    .into_any_element(),
            },
            _ if self.drag != FileDrag::Idle => self.mosaic_under_files(cx),
            _ => self.items_view(cx).into_any_element(),
        }
    }

    fn items_view(&self, cx: &mut Context<Self>) -> Div {
        let items = div().size_full().key_context(ITEMS_CONTEXT);
        match self.open_item {
            Some(open_item) => items.child(self.open_item_view(open_item, cx)),
            None => items.child(self.mosaic.clone()),
        }
    }

    fn frame(&self, window: &Window, cx: &mut Context<Self>) -> WindowFrame {
        let screen = cx.weak_entity();
        let frame = WindowFrame::new(sidebar::plate(cx), self.content(cx))
            .sidebar_column(self.sidebar)
            .overlay(self.overlay)
            .on_collapse(move |window, cx| {
                let _screen_closed = screen.update(cx, |screen, cx| screen.collapse(window, cx));
            });
        let ScreenState::Open(snapshot) = &self.state else {
            return frame;
        };
        let mosaic = self.mosaic.read(cx);
        let (selected, column, view) = (
            mosaic.selection().len(),
            mosaic.column_width(),
            mosaic.view(),
        );
        let counts = self.counts.as_ref();
        let breakpoint = Breakpoint::from_width(window.viewport_size().width);
        let mut frame = sidebar::fill(frame, snapshot, counts, &self.sidebar_entry, cx)
            .inspector(inspector::summary(snapshot, counts, selected));
        if self.is_sidebar_hidden(breakpoint) {
            frame = frame.tool(toolbar::show_sidebar_button(cx));
        }
        if let Some(open_item) = self.open_item {
            return self.with_open_item_tools(frame, open_item, snapshot, breakpoint, cx);
        }
        frame = frame.tool(toolbar::title(snapshot, cx));
        if let Place::Folder(folder) = snapshot.place {
            frame = frame.tool(folders::folder_button(folder, cx));
        }
        if breakpoint != Breakpoint::Compact {
            if view != ViewMode::List {
                frame = frame.tool(toolbar::size_slider(column, cx));
            }
            frame = frame.tool(toolbar::view_switch(view, cx));
        }
        if snapshot.place == Place::Trash {
            return frame.tool(trash::put_back_button(selected, cx));
        }
        let frame = frame.tool(trash::trash_button(selected, cx));
        match breakpoint {
            Breakpoint::Compact => frame.tool(arrivals::import_icon_button(cx)),
            _ => frame.tool(arrivals::import_button(cx)),
        }
    }

    fn is_photo_area_covered(&self, window: &Window) -> bool {
        let breakpoint = Breakpoint::from_width(window.viewport_size().width);
        match self.overlay {
            Overlay::Nothing => false,
            Overlay::Sidebar => breakpoint < Breakpoint::Medium,
            Overlay::Inspector => breakpoint < Breakpoint::Wide,
        }
    }

    fn focus_photos_if_free(&self, window: &mut Window, cx: &mut Context<Self>) {
        let has_photos =
            matches!(&self.state, ScreenState::Open(snapshot) if snapshot.list.count() > 0);
        let is_covered =
            self.open_item.is_some() || self.is_asking(cx) || self.overlay != Overlay::Nothing;
        if has_photos && !is_covered && self.focus.is_focused(window) {
            self.mosaic.focus_handle(cx).focus(window, cx);
        }
    }

    fn show_photos(&mut self, cx: &mut Context<Self>) {
        self.overlay = Overlay::Nothing;
        cx.notify();
    }

    fn with_shortcuts(
        &self,
        content: AnyElement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|screen, _: &ImportFiles, window, cx| {
                screen.choose_files(window, cx);
            }))
            .on_action(
                cx.listener(|screen, _: &NewFolder, window, cx| screen.create_folder(window, cx)),
            )
            .when(!self.reports.is_empty(), |screen| {
                screen.on_action(cx.listener(|screen, _: &ShowLeftOut, window, cx| {
                    screen.show_every_report(window, cx);
                }))
            })
            .when(!self.is_photo_area_covered(window), |screen| {
                self.with_open_item_keys(Self::with_photo_shortcuts(screen, cx), cx)
            })
            .child(content)
            .child(self.notices.clone())
    }

    fn with_photo_shortcuts(screen: Div, cx: &mut Context<Self>) -> Div {
        screen
            .on_action(
                cx.listener(|screen, _: &actions::PasteText, window, cx| screen.paste(window, cx)),
            )
            .on_action(cx.listener(|screen, _: &MoveToTrash, window, cx| {
                screen.trash_selected(window, cx);
            }))
            .on_action(cx.listener(|screen, _: &AddToFolder, window, cx| {
                screen.choose_folder(window, cx);
            }))
            .on_action(cx.listener(|screen, _: &ChooseFolder, window, cx| {
                screen.choose_folder(window, cx);
            }))
    }

    fn is_sidebar_hidden(&self, breakpoint: Breakpoint) -> bool {
        match breakpoint {
            Breakpoint::Wide | Breakpoint::Medium => self.sidebar == ColumnState::Collapsed,
            Breakpoint::Narrow => true,
            Breakpoint::Compact => false,
        }
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.check_drag(cx);
        let content = match self.state {
            ScreenState::FirstRun => first_run::draw(window, cx).into_any_element(),
            _ => self.frame(window, cx).into_any_element(),
        };
        Self::detect_files(div(), cx)
            .relative()
            .size_full()
            .child(self.with_shortcuts(content, window, cx))
            .child(self.menu.clone())
            .child(self.folder_menu.clone())
            .children(self.question.clone())
    }
}
