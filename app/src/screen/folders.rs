use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, Focusable, IntoElement, ParentElement, Pixels,
    Point, Render, Styled, Window, div, px,
};
use rookery::cli::pluralize;
use rookery::store::{Error, FolderId, ItemId, Library, Sequence};
use rookery::tokens::{Color, space, text};
use rookery::ui::{
    Dialog, Icon, IconButton, Intent, Label, MenuCommand, MenuEntry, Notice, SegmentedControl,
    TextField, ThemeExt, fly_to,
};

use super::menu::{on_items, on_screen};
use super::moved::MovedItems;
use super::{Screen, ScreenState};
use crate::folders::{
    DeletedFolder, Destination, FolderChange, FolderContent, FolderTree, add, content_of,
    create_with, delete, move_items, remove,
};
use crate::import::Import;
use crate::place::Place;

const NEW_FOLDER: &str = "New folder";
const NO_PARENT: &str = "Outside other folders";
const DESTINATIONS: [(Destination, &str, &str); 2] = [
    (
        Destination::Library,
        "Keep in library",
        "The items stay in All and in other folders.",
    ),
    (
        Destination::Trash,
        "Move to Trash",
        "Items in another folder or on a page stay.",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TransferMode {
    Add,
    Move { from: FolderId },
}

impl TransferMode {
    fn apply(
        self,
        library: &mut Library,
        items: &[ItemId],
        folder: FolderId,
    ) -> Result<FolderChange, Error> {
        match self {
            Self::Add => add(library, items, folder),
            Self::Move { from } => move_items(library, items, from, folder),
        }
    }
}

struct Target {
    folder: FolderId,
    name: String,
}

struct Arrived {
    sequences: HashSet<Sequence>,
    target: Target,
    change: FolderChange,
}

struct Departure {
    bounds: Bounds<Pixels>,
    color: Color,
}

struct DestinationChoice {
    destination: Destination,
}

impl Render for DestinationChoice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = DESTINATIONS
            .iter()
            .position(|(destination, ..)| *destination == self.destination)
            .unwrap_or_default();
        let options = DESTINATIONS.iter().fold(
            SegmentedControl::new("destination", "What to do with the items", selected),
            |options, (_, name, _)| options.option(*name),
        );
        let choose = cx.processor(|choice: &mut Self, chosen: usize, _, cx| {
            choice.destination = DESTINATIONS[chosen].0;
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(space::S8))
            .child(options.on_choose(choose))
            .child(
                Label::new(DESTINATIONS[selected].2, text::LABEL_SMALL)
                    .color(cx.theme().text.medium),
            )
    }
}

impl Screen {
    fn tree(&self) -> Option<&FolderTree> {
        match &self.state {
            ScreenState::Open(snapshot) => Some(&snapshot.folders),
            _ => None,
        }
    }

    fn target(&self, folder: FolderId) -> Target {
        Target {
            folder,
            name: self.folder_name(folder),
        }
    }

    fn folder_name(&self, folder: FolderId) -> String {
        self.tree()
            .and_then(|tree| tree.find(folder))
            .map(|row| row.name.clone())
            .unwrap_or_default()
    }

    pub(super) fn receive_into_folder(
        &mut self,
        folder: FolderId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.place == Place::Trash {
            let notice = Notice::new("Put the item back before adding it to a folder.");
            return self.show_notice(notice, window, cx);
        }
        let mode = match self.place.folder_id() {
            Some(from) if !window.modifiers().alt => TransferMode::Move { from },
            _ => TransferMode::Add,
        };
        self.arrange(mode, self.target(folder), None, window, cx);
    }

    fn move_to_folder(
        &mut self,
        mode: TransferMode,
        folder: FolderId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let departure = self.departure_of_selection(cx);
        self.arrange(mode, self.target(folder), departure, window, cx);
    }

    fn arrange(
        &mut self,
        mode: TransferMode,
        target: Target,
        departure: Option<Departure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sequences = self.selected(cx);
        if sequences.is_empty() {
            return;
        }
        self.write(
            window,
            cx,
            move |library| {
                let moved = MovedItems::find(library, sequences)?;
                let change = mode.apply(library, &moved.items, target.folder)?;
                Ok(Arrived {
                    sequences: moved.sequences,
                    target,
                    change,
                })
            },
            move |screen, arrived, window, cx| {
                screen.announce_arrived(mode, arrived, departure, window, cx);
            },
        );
    }

    fn announce_arrived(
        &mut self,
        mode: TransferMode,
        arrived: Arrived,
        departure: Option<Departure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Arrived {
            sequences,
            target: Target { folder, name },
            change,
        } = arrived;
        if change.changed_count() == 0 {
            let notice = Notice::new(describe_already_there(sequences.len(), &name));
            return self.show_notice(notice, window, cx);
        }
        if let Some(departure) = departure {
            let colors = [departure.color; 3];
            fly_to(departure.bounds, folder.to_string(), colors, window, cx);
        }
        let message = describe_move(mode, change.changed_count(), &name);
        self.offer_folder_undo(message, sequences, change, window, cx);
    }

    fn remove_selected(&mut self, folder: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let sequences = self.selected(cx);
        if sequences.is_empty() {
            return;
        }
        let name = self.folder_name(folder);
        self.write(
            window,
            cx,
            move |library| {
                let moved = MovedItems::find(library, sequences)?;
                let change = remove(library, &moved.items, folder)?;
                Ok((moved.sequences, change))
            },
            move |screen, (sequences, change), window, cx| {
                let items = pluralize(change.changed_count(), "item removed", "items removed");
                let message = format!("{items} from {name}.");
                screen.offer_folder_undo(message, sequences, change, window, cx);
            },
        );
    }

    fn offer_folder_undo(
        &mut self,
        message: String,
        sequences: HashSet<Sequence>,
        change: FolderChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leaving = sequences;
        let undo = on_screen(cx, move |screen, window, cx| {
            let change = change.clone();
            screen.write(
                window,
                cx,
                move |library| change.undo(library),
                |_, (), _, _| {},
            );
        });
        self.show_notice(Notice::new(message).offer("Undo", undo), window, cx);
    }

    fn departure_of_selection(&self, cx: &App) -> Option<Departure> {
        if self.open_item.is_some() {
            return None;
        }
        let mosaic = self.mosaic.read(cx);
        let photo = mosaic
            .selection()
            .indices()
            .find_map(|index| mosaic.photo(index))?;
        Some(Departure {
            bounds: photo.origin(),
            color: photo.color(),
        })
    }

    pub(super) fn folder_entries(
        &self,
        asked: &Rc<HashSet<Sequence>>,
        cx: &Context<Self>,
    ) -> Vec<MenuEntry> {
        let add = MenuCommand::new("Add to folder")
            .icon(Icon::Folder)
            .shortcut("F")
            .submenu(self.folder_choices(TransferMode::Add, asked, cx));
        let Place::Folder(opened) = self.place else {
            return vec![add.into()];
        };
        let move_items = TransferMode::Move { from: opened };
        vec![
            add.into(),
            MenuCommand::new("Move to folder")
                .icon(Icon::Right)
                .submenu(self.folder_choices(move_items, asked, cx))
                .into(),
            MenuCommand::new(format!("Remove from {}", self.folder_name(opened)))
                .icon(Icon::Minus)
                .on_choose(on_items(cx, asked, move |screen, window, cx| {
                    screen.remove_selected(opened, window, cx);
                }))
                .into(),
        ]
    }

    fn folder_choices(
        &self,
        mode: TransferMode,
        asked: &Rc<HashSet<Sequence>>,
        cx: &Context<Self>,
    ) -> Vec<MenuEntry> {
        let new = MenuCommand::new(NEW_FOLDER)
            .icon(Icon::Plus)
            .on_choose(on_items(cx, asked, move |screen, window, cx| {
                screen.ask_name_for_selection(mode, window, cx);
            }));
        let mut entries = vec![new.into()];
        let Some(tree) = self.tree() else {
            return entries;
        };
        let others = tree
            .rows()
            .iter()
            .filter(|row| self.place != Place::Folder(row.id));
        for row in others {
            let folder = row.id;
            entries.push(
                MenuCommand::new(tree.name_with_parent(row))
                    .icon(Icon::Folder)
                    .on_choose(on_items(cx, asked, move |screen, window, cx| {
                        screen.move_to_folder(mode, folder, window, cx);
                    }))
                    .into(),
            );
        }
        entries
    }

    pub(super) fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = Rc::new(self.selected(cx));
        if self.place == Place::Trash || asked.is_empty() {
            return;
        }
        let point = self.departure_of_selection(cx).map_or_else(
            || Bounds::new(Point::default(), window.viewport_size()).center(),
            |departure| departure.bounds.center(),
        );
        let entries = self.folder_choices(TransferMode::Add, &asked, cx);
        self.show_menu(entries, point, window, cx);
    }

    pub(super) fn open_folder_menu(
        &mut self,
        folder: FolderId,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = vec![
            MenuCommand::new("New folder inside")
                .icon(Icon::Plus)
                .on_choose(on_screen(cx, move |screen, window, cx| {
                    screen.ask_new_folder_name(Some(folder), window, cx);
                }))
                .into(),
            MenuCommand::new("Rename")
                .icon(Icon::Edit)
                .on_choose(on_screen(cx, move |screen, window, cx| {
                    screen.ask_rename(folder, window, cx);
                }))
                .into(),
            self.move_folder_command(folder, cx).into(),
            MenuEntry::Divider,
            MenuCommand::new("Delete folder")
                .icon(Icon::Trash)
                .intent(Intent::Destructive)
                .on_choose(on_screen(cx, move |screen, window, cx| {
                    screen.check_before_deleting(folder, window, cx);
                }))
                .into(),
        ];
        self.folder_menu.update(cx, |menu, cx| {
            menu.set_entries(entries, cx);
            menu.open_at(point, window, cx);
        });
    }

    fn move_folder_command(&self, folder: FolderId, cx: &Context<Self>) -> MenuCommand {
        let move_command = MenuCommand::new("Move into").icon(Icon::Folder);
        let Some(tree) = self.tree() else {
            return move_command.disabled("The library is not open.");
        };
        let parent = tree.find(folder).and_then(|row| row.parent);
        let own_subtree = tree.subtree(folder);
        let go_to = |new: Option<FolderId>| {
            on_screen(cx, move |screen, window, cx| {
                screen.move_folder(folder, new, window, cx);
            })
        };
        let top_level = parent.map(|_| {
            MenuCommand::new(NO_PARENT)
                .icon(Icon::Library)
                .on_choose(go_to(None))
        });
        let others = tree
            .rows()
            .iter()
            .filter(|row| Some(row.id) != parent && !own_subtree.contains(row))
            .map(|row| {
                MenuCommand::new(tree.name_with_parent(row))
                    .icon(Icon::Folder)
                    .on_choose(go_to(Some(row.id)))
            });
        let places: Vec<MenuEntry> = top_level
            .into_iter()
            .chain(others)
            .map(MenuEntry::from)
            .collect();
        if places.is_empty() {
            move_command.disabled("There is no other folder.")
        } else {
            move_command.submenu(places)
        }
    }

    fn move_folder(
        &mut self,
        folder: FolderId,
        new: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = self
            .tree()
            .and_then(|tree| tree.find(folder))
            .and_then(|row| row.parent);
        let name = self.folder_name(folder);
        let message = match new {
            Some(parent) => format!("{name} is now inside {}.", self.folder_name(parent)),
            None => format!("{name} is now outside other folders."),
        };
        self.write(
            window,
            cx,
            move |library| library.move_folder(folder, new),
            move |screen, (), window, cx| {
                let undo = on_screen(cx, move |screen, window, cx| {
                    screen.write(
                        window,
                        cx,
                        move |library| library.move_folder(folder, existing),
                        |_, (), _, _| {},
                    );
                });
                screen.show_notice(Notice::new(message).offer("Undo", undo), window, cx);
            },
        );
    }

    pub(super) fn create_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_folder.is_some() {
            self.ask_new_folder_name(None, window, cx);
        }
    }

    fn ask_new_folder_name(
        &mut self,
        inside: Option<FolderId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = match inside {
            Some(parent) => format!("It goes inside {}.", self.folder_name(parent)),
            None => "It appears in the sidebar, under Folders.".to_owned(),
        };
        let question = NameQuestion {
            title: NEW_FOLDER,
            message,
            confirm_label: "Create folder",
            name: NEW_FOLDER.to_owned(),
        };
        self.ask_name(question, window, cx, move |screen, name, window, cx| {
            screen.write(
                window,
                cx,
                move |library| library.create_folder(&name, inside),
                |_, _, _, _| {},
            );
        });
    }

    fn ask_name_for_selection(
        &mut self,
        mode: TransferMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sequences = self.selected(cx);
        if sequences.is_empty() {
            return;
        }
        let items = pluralize(sequences.len(), "selected item", "selected items");
        let question = NameQuestion {
            title: NEW_FOLDER,
            message: format!("It starts with {items}."),
            confirm_label: "Create folder",
            name: NEW_FOLDER.to_owned(),
        };
        self.ask_name(question, window, cx, move |screen, name, window, cx| {
            let sequences = sequences.clone();
            screen.write(
                window,
                cx,
                move |library| {
                    let moved = MovedItems::find(library, sequences)?;
                    let (folder, change) = create_with(library, &name, |library, folder| {
                        mode.apply(library, &moved.items, folder)
                    })?;
                    let name = stored_name(library, folder).unwrap_or(name);
                    Ok(Arrived {
                        sequences: moved.sequences,
                        target: Target { folder, name },
                        change,
                    })
                },
                move |screen, arrived, window, cx| {
                    screen.announce_arrived(mode, arrived, None, window, cx);
                },
            );
        });
    }

    fn ask_rename(&mut self, folder: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let question = NameQuestion {
            title: "Rename folder",
            message: "The items stay in it.".to_owned(),
            confirm_label: "Rename",
            name: self.folder_name(folder),
        };
        self.ask_name(question, window, cx, move |screen, name, window, cx| {
            screen.write(
                window,
                cx,
                move |library| library.rename_folder(folder, &name),
                |_, (), _, _| {},
            );
        });
    }

    fn ask_name(
        &mut self,
        question: NameQuestion,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_answer: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let field = cx.new(|cx| {
            let mut field = TextField::new("Folder name", cx).with_text(&question.name, cx);
            field.select_all(window, cx);
            field
        });
        let (written, focus) = (field.clone(), field.focus_handle(cx));
        self.ask(
            move |cx| {
                Dialog::new(question.title, question.message, question.confirm_label, cx)
                    .content(field, Some(focus))
            },
            move |screen, window, cx| {
                let name = written.read(cx).text(cx).to_owned();
                on_answer(screen, name, window, cx);
            },
            window,
            cx,
        );
    }

    fn check_before_deleting(
        &mut self,
        folder: FolderId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.write(
            window,
            cx,
            move |library| content_of(&library.reader()?, folder),
            move |screen, content, window, cx| {
                screen.ask_before_deleting(folder, content, window, cx);
            },
        );
    }

    fn ask_before_deleting(
        &mut self,
        folder: FolderId,
        content: FolderContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_asking(cx) {
            return;
        }
        let title = format!("Delete the folder {}?", self.folder_name(folder));
        let choice = cx.new(|_| DestinationChoice {
            destination: Destination::default(),
        });
        let updated = (!content.items.is_empty()).then(|| choice.clone());
        let message = describe_content(content.items.len(), content.folders);
        let asked = Arc::new(content.items);
        self.ask(
            move |cx| {
                let dialog =
                    Dialog::new(title, message, "Delete folder", cx).intent(Intent::Destructive);
                match updated {
                    Some(choice) => dialog.content(choice, None),
                    None => dialog,
                }
            },
            move |screen, window, cx| {
                let destination = choice.read(cx).destination;
                screen.delete_folder(folder, destination, asked.clone(), window, cx);
            },
            window,
            cx,
        );
        self.question_folder = Some(folder);
    }

    fn may_be_deleted(&self, folder: FolderId, cx: &App) -> bool {
        let Some((tree, asked_folder)) = self.tree().zip(self.question_folder) else {
            return false;
        };
        let leaving = tree.subtree(asked_folder);
        self.is_asking(cx) && leaving.iter().any(|row| row.id == folder)
    }

    pub(super) fn remaining_destination(&self, cx: &App) -> Option<FolderId> {
        self.place
            .folder_id()
            .filter(|folder| !self.may_be_deleted(*folder, cx))
    }

    pub(super) fn describe_where_added(&self, import: &Import) -> Option<String> {
        let destination = import.destination();
        if destination == self.place.folder_id() || import.added() == 0 {
            return None;
        }
        match destination {
            Some(folder) => {
                let row = self.tree()?.find(folder)?;
                Some(format!("in {}", row.name))
            }
            None if import.has_folders() => Some("in the library".to_owned()),
            None => Some("in the Inbox".to_owned()),
        }
    }

    fn delete_folder(
        &mut self,
        folder: FolderId,
        destination: Destination,
        asked: Arc<HashSet<ItemId>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self.folder_name(folder);
        self.write(
            window,
            cx,
            move |library| delete(library, folder, destination, &asked),
            move |screen, deleted, window, cx| {
                screen.leave_deleted(&deleted);
                let message = describe_deleted(&name, &deleted);
                let undo = on_screen(cx, move |screen, window, cx| {
                    let deleted = deleted.clone();
                    screen.write(
                        window,
                        cx,
                        move |library| deleted.restore(library),
                        |_, (), _, _| {},
                    );
                });
                screen.show_notice(Notice::new(message).offer("Undo", undo), window, cx);
            },
        );
    }

    fn leave_deleted(&mut self, deleted: &DeletedFolder) {
        if let Place::Folder(opened) = self.place
            && deleted.folders.contains(&opened)
        {
            self.place = deleted.parent.map_or(Place::All, Place::Folder);
        }
    }
}

struct NameQuestion {
    title: &'static str,
    message: String,
    confirm_label: &'static str,
    name: String,
}

fn stored_name(library: &Library, folder: FolderId) -> Option<String> {
    let tree = FolderTree::read(&library.reader().ok()?).ok()?;
    tree.find(folder).map(|row| row.name.clone())
}

fn describe_already_there(items: usize, folder: &str) -> String {
    match items {
        1 => format!("It is already in {folder}."),
        _ => format!("They are already in {folder}."),
    }
}

fn describe_move(mode: TransferMode, items: usize, folder: &str) -> String {
    match mode {
        TransferMode::Add => {
            let items = pluralize(items, "item added", "items added");
            format!("{items} to {folder}.")
        }
        TransferMode::Move { .. } => {
            let items = pluralize(items, "item moved", "items moved");
            format!("{items} to {folder}.")
        }
    }
}

fn describe_deleted(name: &str, deleted: &DeletedFolder) -> String {
    let result = match deleted.trashed.len() {
        0 => format!("Folder {name} deleted."),
        items => format!(
            "Folder {name} deleted, {} in Trash.",
            pluralize(items, "item", "items")
        ),
    };
    if deleted.late_in_inbox == 0 {
        return result;
    }
    let late = pluralize(
        deleted.late_in_inbox,
        "item that arrived later is",
        "items that arrived later are",
    );
    format!("{result} {late} in the Inbox.")
}

fn describe_content(item_count: usize, folder_count: usize) -> String {
    let items = pluralize(item_count, "item", "items");
    match (item_count, folder_count) {
        (0, 0) => "It is empty.".to_owned(),
        (_, 0) => format!("It has {items}."),
        (0, 1) => "It has 1 folder inside, which is deleted too.".to_owned(),
        (0, folders) => format!("It has {folders} folders inside, which are deleted too."),
        (_, 1) => format!("It has {items}. The folder inside is deleted too."),
        (_, folders) => format!("It has {items}. The {folders} folders inside are deleted too."),
    }
}

pub fn folder_button(folder: FolderId, cx: &mut Context<Screen>) -> IconButton {
    IconButton::new("folder-options", Icon::Options, "Folder actions").on_click(cx.listener(
        move |screen, click: &ClickEvent, window, cx| {
            screen.open_folder_menu(folder, click.position(), window, cx);
        },
    ))
}
