use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    App, AppContext, ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    UniformListScrollHandle, Window, div, point, prelude::FluentBuilder, px, uniform_list,
};
use rookery::cli::{format_number, pluralize};
use rookery::store::Error;
use rookery::tokens::{height, radius, space, stroke, text};
use rookery::ui::{Dialog, DialogAnswer, Label, Notice, ScrollBar, ThemeExt, to_hsla};

use super::Screen;
use super::menu::on_screen;
use crate::import::{Import, LeftOut, Reason};

const QUESTION: &str = "Copy the list of what was left out?";
const COPY: &str = "Copy list";
const SHOW_WHICH: &str = "Show them";
const ROW_HEIGHT: f32 = height::CONTROL_LARGE + space::S8;
const VISIBLE_ROWS: u8 = 6;

pub enum ImportEnd {
    Completed,
    Canceled,
    Blocked(Error),
}

#[derive(Clone)]
struct Row {
    path: PathBuf,
    reason: SharedString,
}

pub struct Report {
    rows: Vec<Row>,
    origin: String,
}

impl Report {
    pub fn new(left_out: Vec<LeftOut>, end: &ImportEnd) -> Self {
        let origin = match end {
            ImportEnd::Blocked(error) => format!(": {error}"),
            ImportEnd::Completed | ImportEnd::Canceled => String::new(),
        };
        let rows = left_out
            .into_iter()
            .map(|left_out| Row {
                reason: describe_reason(&left_out, end).into(),
                path: left_out.path,
            })
            .collect();
        Self { rows, origin }
    }

    fn newest_first(reports: &[Rc<Self>]) -> Self {
        Self {
            rows: reports
                .iter()
                .rev()
                .flat_map(|report| report.rows.iter().cloned())
                .collect(),
            origin: format!(" in {} imports", format_number(reports.len())),
        }
    }

    fn message(&self) -> String {
        let count = pluralize(self.rows.len(), "was left out", "were left out");
        let origin = &self.origin;
        format!("{count}{origin}. Magpie did not touch the originals.")
    }

    fn clipboard_text(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|row| format!("{}\t{}", row.path.display(), row.reason))
            .collect();
        rows.join("\n")
    }
}

struct LeftOutList {
    report: Rc<Report>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl LeftOutList {
    fn rows(&self, range: Range<usize>, cx: &App) -> Vec<impl IntoElement + use<>> {
        self.report.rows[range.clone()]
            .iter()
            .zip(range)
            .map(|(row, index)| draw_row(index, row, cx))
            .collect()
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let (current, end) = (handle.offset().y, -handle.max_offset().y);
        let row = px(ROW_HEIGHT);
        let page = row * f32::from(VISIBLE_ROWS);
        let new = match event.keystroke.key.as_str() {
            "down" => current - row,
            "up" => current + row,
            "pagedown" => current - page,
            "pageup" => current + page,
            "home" => px(0.0),
            "end" => end,
            _ => return,
        };
        handle.set_offset(point(px(0.0), new.clamp(end, px(0.0))));
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for LeftOutList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.report.rows.len();
        let visible = count.min(VISIBLE_ROWS.into());
        let visible = u8::try_from(visible).unwrap_or(VISIBLE_ROWS);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let ring = to_hsla(cx.theme().border.strong);
        let rows = uniform_list(
            "rows",
            count,
            cx.processor(|list, range, _, cx| list.rows(range, cx)),
        );
        let shows_ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id("left-out")
            .role(Role::List)
            .aria_label("What was left out")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::handle_key))
            .relative()
            .h(px(f32::from(visible) * ROW_HEIGHT))
            .child(rows.track_scroll(&self.scroll).size_full())
            .child(ScrollBar::from_handle("scroll", &handle))
            .when(shows_ring, |list| {
                list.child(
                    div()
                        .absolute()
                        .inset(px(-space::S8))
                        .rounded(px(radius::CONTROL))
                        .border(px(stroke::BRAND))
                        .border_color(ring),
                )
            })
    }
}

impl Screen {
    pub(super) fn finish_import(
        &mut self,
        import: Import,
        end: ImportEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = self.describe_where_added(&import);
        let notice = summary(&import, &end, position.as_deref());
        let only_canceled = matches!(end, ImportEnd::Canceled) && import.failures().is_empty();
        let left_out = import.into_left_out();
        if left_out.is_empty() {
            self.show_notice(notice, window, cx);
            return;
        }
        let report = self.keep_report(Report::new(left_out, &end));
        if only_canceled {
            self.offer_list(notice, report, window, cx);
        } else {
            self.show_notice(notice, window, cx);
            self.show_list(report, window, cx);
        }
    }

    pub(super) fn keep_report(&mut self, report: Report) -> Rc<Report> {
        let report = Rc::new(report);
        self.reports.push(Rc::clone(&report));
        report
    }

    pub(super) fn show_list(
        &mut self,
        report: Rc<Report>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.queued_lists.push_back(report);
        self.show_next_list(window, cx);
    }

    pub(super) fn show_every_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let report = match self.reports.as_slice() {
            [] => return,
            [only] => Rc::clone(only),
            several => Rc::new(Report::newest_first(several)),
        };
        self.show_list(report, window, cx);
    }

    pub(super) fn show_next_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_asking(cx) {
            return;
        }
        let Some(report) = self.queued_lists.pop_front() else {
            return;
        };
        let focus = cx.focus_handle().tab_stop(true);
        let list = cx.new(|_| LeftOutList {
            report: Rc::clone(&report),
            focus: focus.clone(),
            scroll: UniformListScrollHandle::new(),
        });
        let message = report.message();
        self.open_dialog(
            |cx| Dialog::new(QUESTION, message, COPY, cx).content(list, Some(focus)),
            move |screen, answer, window, cx| match answer {
                DialogAnswer::Confirmed => {
                    cx.write_to_clipboard(ClipboardItem::new_string(report.clipboard_text()));
                    screen.show_notice(Notice::new("List copied."), window, cx);
                }
                DialogAnswer::Canceled => {
                    let notice = Notice::new("The list is still in the File menu.");
                    screen.offer_list(notice, Rc::clone(&report), window, cx);
                }
            },
            window,
            cx,
        );
    }

    fn offer_list(
        &mut self,
        notice: Notice,
        report: Rc<Report>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let show = on_screen(cx, move |screen, window, cx| {
            screen.show_list(Rc::clone(&report), window, cx);
        });
        self.show_notice(notice.offer(SHOW_WHICH, show), window, cx);
    }
}

fn draw_row(index: usize, row: &Row, cx: &App) -> impl IntoElement + use<> {
    let colors = &cx.theme().text;
    let folder = row.path.parent().map(file_name_of).unwrap_or_default();
    let name = file_name_of(&row.path);
    div()
        .id(index)
        .role(Role::ListItem)
        .aria_label(name.clone())
        .flex()
        .flex_col()
        .justify_center()
        .w_full()
        .h(px(ROW_HEIGHT))
        .pr(px(space::S12))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(space::S8))
                .child(Label::new(name, text::BODY_MEDIUM).truncated_middle())
                .child(
                    Label::new(folder, text::LABEL_SMALL)
                        .id("folder")
                        .color(colors.weak)
                        .truncated(),
                ),
        )
        .child(
            Label::new(row.reason.clone(), text::LABEL_SMALL)
                .id("reason")
                .color(colors.medium)
                .truncated(),
        )
}

fn summary(import: &Import, end: &ImportEnd, position: Option<&str>) -> Notice {
    let added = pluralize(import.added(), "file added", "files added");
    let added = match position {
        Some(position) => format!("{added} {position}"),
        None => added,
    };
    let left_out = format_number(import.left_out_count());
    match (end, import.failures()) {
        (ImportEnd::Blocked(error), _) => {
            let last = match import.without_their_folder() {
                0 => String::new(),
                1 => ", the last one in the Inbox".to_owned(),
                items => format!(", the last {} in the Inbox", format_number(items)),
            };
            Notice::error(format!(
                "{added} before stopping{last}, {left_out} left out: {error}"
            ))
        }
        (ImportEnd::Canceled, _) => Notice::new(format!("Canceled. {added}, {left_out} left out.")),
        (ImportEnd::Completed, []) if import.total() == 0 => {
            Notice::new("There were no files to add.")
        }
        (ImportEnd::Completed, []) => Notice::new(format!("{added}.")),
        (ImportEnd::Completed, [failure]) => Notice::error(format!(
            "{added}. {} was left out: {}",
            file_name_of(&failure.path),
            describe_reason(failure, end)
        )),
        (ImportEnd::Completed, _) => Notice::error(format!("{added}, {left_out} left out.")),
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn describe_reason(left_out: &LeftOut, end: &ImportEnd) -> String {
    match (&left_out.reason, end) {
        (Reason::NotReached, ImportEnd::Blocked(error)) => {
            format!("Not added: {}.", error.what_happened())
        }
        (Reason::NotReached, ImportEnd::Canceled) => {
            "Not added: the import was canceled.".to_owned()
        }
        (Reason::NotReached, ImportEnd::Completed) => {
            "Not added: the import stopped earlier.".to_owned()
        }
        (Reason::UnreadableFolder, _) => {
            "Could not open the folder. Nothing in it was added.".to_owned()
        }
        (Reason::Failed(Error::File { path, cause }), _) if *path == left_out.path => {
            match cause.kind() {
                ErrorKind::NotFound => "It is no longer there.".to_owned(),
                ErrorKind::PermissionDenied => "No permission to read it.".to_owned(),
                _ => format!("Could not read it: {cause}."),
            }
        }
        (Reason::Failed(error), _) => format!("Could not add it: {}.", error.what_happened()),
    }
}
