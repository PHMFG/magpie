use std::collections::{HashMap, HashSet};

use rookery::store::{Error, Folder, FolderId, ItemId, Library, Query, Reader, Rule};

use crate::trash::put_back_remaining;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub name: String,
    pub depth: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderTree {
    rows: Vec<FolderRow>,
}

impl FolderTree {
    pub fn read(reader: &Reader) -> Result<Self, Error> {
        reader.folders().map(Self::new)
    }

    pub fn new(folders: Vec<Folder>) -> Self {
        let existing: HashSet<FolderId> = folders.iter().map(|folder| folder.id).collect();
        let mut by_parent: HashMap<Option<FolderId>, Vec<Folder>> = HashMap::new();
        for folder in folders {
            let parent = folder.parent.filter(|parent| existing.contains(parent));
            by_parent.entry(parent).or_default().push(folder);
        }
        let mut tree = Self::default();
        tree.grow(None, 0, &mut by_parent);
        tree
    }

    fn grow(
        &mut self,
        parent: Option<FolderId>,
        depth: usize,
        by_parent: &mut HashMap<Option<FolderId>, Vec<Folder>>,
    ) {
        for folder in by_parent.remove(&parent).unwrap_or_default() {
            self.rows.push(FolderRow {
                id: folder.id,
                parent,
                name: folder.name,
                depth,
            });
            self.grow(Some(folder.id), depth + 1, by_parent);
        }
    }

    pub fn rows(&self) -> &[FolderRow] {
        &self.rows
    }

    pub fn find(&self, folder: FolderId) -> Option<&FolderRow> {
        self.rows.iter().find(|row| row.id == folder)
    }

    pub fn subtree(&self, folder: FolderId) -> &[FolderRow] {
        let Some(start) = self.rows.iter().position(|row| row.id == folder) else {
            return &[];
        };
        let depth = self.rows[start].depth;
        let inside = self.rows[start + 1..]
            .iter()
            .take_while(|row| row.depth > depth)
            .count();
        &self.rows[start..=start + inside]
    }

    pub fn name_with_parent(&self, row: &FolderRow) -> String {
        match row.parent.and_then(|parent| self.find(parent)) {
            Some(parent) => format!("{}, in {}", row.name, parent.name),
            None => row.name.clone(),
        }
    }
}

struct Membership {
    item: ItemId,
    folders: Vec<FolderId>,
    is_in_use: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FolderLink {
    folder: FolderId,
    items: Vec<ItemId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderChange {
    added: Vec<FolderLink>,
    removed: Vec<FolderLink>,
}

impl FolderChange {
    pub fn changed_count(&self) -> usize {
        self.added
            .iter()
            .chain(&self.removed)
            .flat_map(|link| &link.items)
            .collect::<HashSet<_>>()
            .len()
    }

    fn put(&mut self, memberships: &[Membership], folder: FolderId) {
        self.added.extend(link(memberships, folder, |current| {
            !current.contains(&folder)
        }));
    }

    fn remove(&mut self, memberships: &[Membership], folder: FolderId) {
        self.removed.extend(link(memberships, folder, |current| {
            current.contains(&folder)
        }));
    }

    fn apply(self, library: &mut Library) -> Result<Self, Error> {
        let mut done = Self::default();
        if let Err(error) = self.apply_recording(library, &mut done) {
            let _first_error_wins = done.undo(library);
            return Err(error);
        }
        Ok(done)
    }

    fn apply_recording(self, library: &mut Library, done: &mut Self) -> Result<(), Error> {
        for link in self.added {
            library.add_to_folder(&link.items, link.folder)?;
            done.added.push(link);
        }
        for link in self.removed {
            library.remove_from_folder(&link.items, link.folder)?;
            done.removed.push(link);
        }
        Ok(())
    }

    pub fn undo(&self, library: &mut Library) -> Result<(), Error> {
        add_to_folders(library, &self.removed)?;
        remove_from_folders(library, &self.added)
    }
}

pub fn create_with(
    library: &mut Library,
    name: &str,
    arrange: impl FnOnce(&mut Library, FolderId) -> Result<FolderChange, Error>,
) -> Result<(FolderId, FolderChange), Error> {
    let folder = library.create_folder(name, None)?;
    match arrange(library, folder) {
        Ok(change) => Ok((folder, change)),
        Err(error) => {
            let _first_error_wins = library.delete_folder(folder);
            Err(error)
        }
    }
}

pub fn add(
    library: &mut Library,
    items: &[ItemId],
    folder: FolderId,
) -> Result<FolderChange, Error> {
    let memberships = read_memberships(&library.reader()?, items)?;
    let mut change = FolderChange::default();
    change.put(&memberships, folder);
    change.apply(library)
}

pub fn remove(
    library: &mut Library,
    items: &[ItemId],
    folder: FolderId,
) -> Result<FolderChange, Error> {
    let reader = library.reader()?;
    let memberships = read_memberships(&reader, items)?;
    let mut change = FolderChange::default();
    for row in FolderTree::read(&reader)?.subtree(folder) {
        change.remove(&memberships, row.id);
    }
    change.apply(library)
}

pub fn move_items(
    library: &mut Library,
    items: &[ItemId],
    from: FolderId,
    to: FolderId,
) -> Result<FolderChange, Error> {
    if from == to {
        return Ok(FolderChange::default());
    }
    let reader = library.reader()?;
    let memberships = read_memberships(&reader, items)?;
    let mut change = FolderChange::default();
    change.put(&memberships, to);
    for row in FolderTree::read(&reader)?.subtree(from) {
        if row.id != to {
            change.remove(&memberships, row.id);
        }
    }
    change.apply(library)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Destination {
    #[default]
    Library,
    Trash,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderContent {
    pub items: HashSet<ItemId>,
    pub folders: usize,
}

pub fn content_of(reader: &Reader, folder: FolderId) -> Result<FolderContent, Error> {
    let folders = FolderTree::read(reader)?.subtree(folder).len();
    if folders == 0 {
        return Err(Error::FolderNotFound);
    }
    Ok(FolderContent {
        items: reader.item_ids(&items_in(folder))?.into_iter().collect(),
        folders: folders - 1,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletedFolder {
    pub parent: Option<FolderId>,
    pub folders: Vec<FolderId>,
    pub trashed: Vec<ItemId>,
    pub late_in_inbox: usize,
}

pub fn delete(
    library: &mut Library,
    folder: FolderId,
    destination: Destination,
    asked: &HashSet<ItemId>,
) -> Result<DeletedFolder, Error> {
    Deletion::read(&library.reader()?, folder, destination, asked)?.finish(library, asked)
}

struct Deletion {
    folder: FolderId,
    parent: Option<FolderId>,
    folders: Vec<FolderId>,
    trashed: Vec<ItemId>,
}

impl Deletion {
    fn read(
        reader: &Reader,
        folder: FolderId,
        destination: Destination,
        asked: &HashSet<ItemId>,
    ) -> Result<Self, Error> {
        let tree = FolderTree::read(reader)?;
        let parent = tree.find(folder).ok_or(Error::FolderNotFound)?.parent;
        let folders: Vec<FolderId> = tree.subtree(folder).iter().map(|row| row.id).collect();
        let trashed = match destination {
            Destination::Library => Vec::new(),
            Destination::Trash => {
                let mut expected = reader.item_ids(&items_in(folder))?;
                expected.retain(|item| asked.contains(item));
                only_in(reader, &expected, &folders)?
                    .into_iter()
                    .filter(|membership| !membership.is_in_use)
                    .map(|membership| membership.item)
                    .collect()
            }
        };
        Ok(Self {
            folder,
            parent,
            folders,
            trashed,
        })
    }

    fn finish(
        self,
        library: &mut Library,
        asked: &HashSet<ItemId>,
    ) -> Result<DeletedFolder, Error> {
        let late_in_inbox = self.count_late(&library.reader()?, asked)?;
        delete_with_items(library, self.folder, &self.trashed)?;
        Ok(DeletedFolder {
            parent: self.parent,
            folders: self.folders,
            trashed: self.trashed,
            late_in_inbox,
        })
    }

    fn count_late(&self, reader: &Reader, asked: &HashSet<ItemId>) -> Result<usize, Error> {
        let mut late = reader.item_ids(&items_in(self.folder))?;
        late.retain(|item| !asked.contains(item));
        Ok(only_in(reader, &late, &self.folders)?.len())
    }
}

fn delete_with_items(
    library: &mut Library,
    folder: FolderId,
    items: &[ItemId],
) -> Result<(), Error> {
    library.delete_folder(folder)?;
    if items.is_empty() {
        return Ok(());
    }
    if let Err(error) = library.move_to_trash(items) {
        let _first_error_wins = library.restore_folder(folder);
        return Err(error);
    }
    Ok(())
}

impl DeletedFolder {
    pub fn restore(&self, library: &mut Library) -> Result<(), Error> {
        let tree = FolderTree::read(&library.reader()?)?;
        if let Some(folder) = self.folders.first()
            && tree.find(*folder).is_none()
        {
            library.restore_folder(*folder)?;
        }
        put_back_remaining(library, &self.trashed)
    }
}

fn only_in(
    reader: &Reader,
    items: &[ItemId],
    folders: &[FolderId],
) -> Result<Vec<Membership>, Error> {
    let mut memberships = read_memberships(reader, items)?;
    memberships.retain(|membership| {
        membership
            .folders
            .iter()
            .all(|folder| folders.contains(folder))
    });
    Ok(memberships)
}

fn items_in(folder: FolderId) -> Query {
    Query::default().with(Rule::Folder(folder))
}

fn read_memberships(reader: &Reader, items: &[ItemId]) -> Result<Vec<Membership>, Error> {
    items
        .iter()
        .map(|item| {
            let details = reader.details(*item)?;
            Ok(Membership {
                item: *item,
                folders: details.folders,
                is_in_use: !details.usages.is_empty(),
            })
        })
        .collect()
}

fn link(
    memberships: &[Membership],
    folder: FolderId,
    changes: impl Fn(&[FolderId]) -> bool,
) -> Option<FolderLink> {
    let items: Vec<ItemId> = memberships
        .iter()
        .filter(|membership| changes(&membership.folders))
        .map(|membership| membership.item)
        .collect();
    (!items.is_empty()).then_some(FolderLink { folder, items })
}

fn add_to_folders(library: &mut Library, links: &[FolderLink]) -> Result<(), Error> {
    links
        .iter()
        .try_for_each(|link| library.add_to_folder(&link.items, link.folder))
}

fn remove_from_folders(library: &mut Library, links: &[FolderLink]) -> Result<(), Error> {
    links
        .iter()
        .try_for_each(|link| library.remove_from_folder(&link.items, link.folder))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rookery::store::{Author, FolderId, ItemId, Library};
    use tempfile::TempDir;

    use super::{
        DeletedFolder, Deletion, Destination, FolderChange, FolderContent, FolderLink, FolderTree,
        add, content_of, create_with, delete, delete_with_items, move_items, remove,
    };
    use crate::location::author;
    use crate::place::Place;
    use crate::snapshot::Counts;

    fn bytes_on_disk(folder: &Path) -> u64 {
        std::fs::read_dir(folder)
            .expect("the folder exists")
            .map(|entry| {
                let path = entry.expect("the folder can be read").path();
                if path.is_dir() {
                    bytes_on_disk(&path)
                } else {
                    path.metadata().expect("the file exists").len()
                }
            })
            .sum()
    }

    struct Workbench {
        temp_dir: TempDir,
        library: Library,
    }

    impl Workbench {
        fn new() -> Self {
            let place = tempfile::tempdir().expect("the temporary folder accepts writes");
            let library = Library::open_or_create(place.path().join("library"), author())
                .expect("the folder is new");
            Self {
                temp_dir: place,
                library,
            }
        }

        fn add(&mut self, names: &[&str]) -> Vec<ItemId> {
            names
                .iter()
                .map(|name| {
                    let file = self.temp_dir.path().join(name);
                    std::fs::write(&file, name).expect("the folder accepts writes");
                    self.library.add(&file).expect("the file is added").item()
                })
                .collect()
        }

        fn create_folder(&mut self, name: &str, parent: Option<FolderId>) -> FolderId {
            self.library
                .create_folder(name, parent)
                .expect("the folder is created")
        }

        fn put(&mut self, items: &[ItemId], folder: FolderId) {
            self.library
                .add_to_folder(items, folder)
                .expect("the items go into the folder");
        }

        fn count_in(&self, place: Place) -> usize {
            self.counts()
                .of_place(place)
                .expect("the place has a count")
        }

        fn delete(&mut self, folder: FolderId, destination: Destination) -> DeletedFolder {
            let asked = self.content_of(folder).items;
            delete(&mut self.library, folder, destination, &asked).expect("the folder leaves")
        }

        fn content_of(&self, folder: FolderId) -> FolderContent {
            self.library
                .reader()
                .and_then(|reader| content_of(&reader, folder))
                .expect("the folder exists")
        }

        fn counts(&self) -> Counts {
            Counts::read(self.library.folder()).expect("the library answers")
        }

        fn folders_of(&self, item: ItemId) -> Vec<FolderId> {
            self.library
                .reader()
                .and_then(|reader| reader.details(item))
                .expect("the item exists")
                .folders
        }

        fn folder_names(&self) -> Vec<(String, usize)> {
            self.library
                .reader()
                .and_then(|reader| FolderTree::read(&reader))
                .expect("the library answers")
                .rows()
                .iter()
                .map(|row| (row.name.clone(), row.depth))
                .collect()
        }
    }

    #[test]
    fn an_item_in_three_folders_takes_the_space_of_one() {
        let mut bench = Workbench::new();
        let items = bench.add(&["magpie.txt"]);
        let occupied = |bench: &Workbench| {
            let originals = bench.library.folder().join("originals");
            (bench.counts().bytes, bytes_on_disk(&originals))
        };
        let before = occupied(&bench);
        for name in ["Birds", "Black", "White"] {
            let folder = bench.create_folder(name, None);
            add(&mut bench.library, &items, folder).expect("the item goes into the folder");
        }
        assert_eq!(bench.folders_of(items[0]).len(), 3);
        assert_eq!(bench.count_in(Place::All), 1);
        assert_eq!(occupied(&bench), before);
    }

    #[test]
    fn removing_from_one_folder_keeps_the_others() {
        let mut bench = Workbench::new();
        let items = bench.add(&["magpie.txt"]);
        let (birds, black_birds) = (
            bench.create_folder("Birds", None),
            bench.create_folder("Black", None),
        );
        bench.put(&items, birds);
        bench.put(&items, black_birds);
        let change = remove(&mut bench.library, &items, birds).expect("the item leaves the folder");
        assert_eq!(bench.folders_of(items[0]), [black_birds]);
        change
            .undo(&mut bench.library)
            .expect("the item comes back");
        assert_eq!(bench.folders_of(items[0]), [birds, black_birds]);
    }

    #[test]
    fn removing_from_a_folder_also_removes_from_the_folders_inside_it() {
        let mut bench = Workbench::new();
        let items = bench.add(&["magpie.txt"]);
        let parent = bench.create_folder("References", None);
        let child = bench.create_folder("Songbirds", Some(parent));
        bench.put(&items, child);
        let change =
            remove(&mut bench.library, &items, parent).expect("the item leaves the folder");
        assert_eq!(bench.count_in(Place::Folder(parent)), 0);
        change
            .undo(&mut bench.library)
            .expect("the item comes back");
        assert_eq!(bench.folders_of(items[0]), [child]);
    }

    #[test]
    fn undo_keeps_what_was_already_in_the_folder() {
        let mut bench = Workbench::new();
        let items = bench.add(&["jay.txt", "magpie.txt"]);
        let birds = bench.create_folder("Birds", None);
        bench.put(&items[..1], birds);
        let change = add(&mut bench.library, &items, birds).expect("the items go in");
        assert_eq!(change.changed_count(), 1);
        change
            .undo(&mut bench.library)
            .expect("only the new one leaves");
        assert_eq!(bench.folders_of(items[0]), [birds]);
        assert!(bench.folders_of(items[1]).is_empty());
    }

    #[test]
    fn counts_follow_move_delete_and_undo() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "jay.txt", "magpie.txt"]);
        let parent = bench.create_folder("References", None);
        let child = bench.create_folder("Songbirds", Some(parent));
        let other = bench.create_folder("Posters", None);
        bench.put(&items[..2], child);
        bench.put(&items[2..], other);
        let count = |bench: &Workbench| {
            [
                Place::Inbox,
                Place::Folder(parent),
                Place::Folder(child),
                Place::Folder(other),
            ]
            .map(|place| bench.counts().of_place(place))
        };
        let before = [Some(0), Some(2), Some(2), Some(1)];
        assert_eq!(count(&bench), before);
        let moved = move_items(&mut bench.library, &items[..1], child, other)
            .expect("the item changes folders");
        assert_eq!(count(&bench), [Some(0), Some(1), Some(1), Some(2)]);
        moved.undo(&mut bench.library).expect("the item comes back");
        assert_eq!(count(&bench), before);
        let deleted = bench.delete(parent, Destination::Library);
        assert_eq!(count(&bench), [Some(2), None, None, Some(1)]);
        assert_eq!(bench.count_in(Place::All), 3);
        deleted
            .restore(&mut bench.library)
            .expect("the folder comes back");
        assert_eq!(count(&bench), before);
    }

    #[test]
    fn moving_into_an_inner_folder_leaves_the_item_only_there() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let parent = bench.create_folder("References", None);
        let birds = bench.create_folder("Songbirds", Some(parent));
        let posters = bench.create_folder("Posters", Some(parent));
        bench.put(&items[..1], parent);
        bench.put(&items[1..], posters);
        move_items(&mut bench.library, &items, parent, birds).expect("the items change folders");
        assert_eq!(bench.folders_of(items[0]), [birds]);
        assert_eq!(bench.folders_of(items[1]), [birds]);
    }

    #[test]
    fn dropping_on_the_same_folder_changes_nothing() {
        let mut bench = Workbench::new();
        let items = bench.add(&["magpie.txt"]);
        let parent = bench.create_folder("References", None);
        let child = bench.create_folder("Songbirds", Some(parent));
        bench.put(&items, child);
        let unchanged =
            move_items(&mut bench.library, &items, parent, parent).expect("nothing changes");
        assert_eq!(unchanged.changed_count(), 0);
        assert_eq!(bench.folders_of(items[0]), [child]);
    }

    #[test]
    fn an_item_stays_put_if_the_destination_folder_is_gone() {
        let mut bench = Workbench::new();
        let items = bench.add(&["magpie.txt"]);
        let (birds, vanished) = (
            bench.create_folder("Birds", None),
            bench.create_folder("Gone", None),
        );
        bench.put(&items, birds);
        bench
            .library
            .delete_folder(vanished)
            .expect("the folder leaves");
        assert!(move_items(&mut bench.library, &items, birds, vanished).is_err());
        assert_eq!(bench.folders_of(items[0]), [birds]);
    }

    #[test]
    fn deleting_with_items_keeps_those_in_another_folder_or_a_page() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "jay.txt", "magpie.txt", "toucan.txt"]);
        let parent = bench.create_folder("References", None);
        let child = bench.create_folder("Songbirds", Some(parent));
        let other = bench.create_folder("Posters", None);
        bench.put(&items[..3], child);
        bench.put(&items[3..], parent);
        bench.put(&items[1..2], other);
        Library::open(bench.library.folder(), Author::screen("notebook"))
            .and_then(|mut notebook| notebook.set_usages("Birds.md", &items[2..3]))
            .expect("the other app reports the use");
        let deleted = bench.delete(parent, Destination::Trash);
        let mut expected = vec![items[0], items[3]];
        let mut trashed = deleted.trashed.clone();
        expected.sort();
        trashed.sort();
        assert_eq!(trashed, expected);
        assert_eq!(bench.count_in(Place::Trash), 2);
        assert_eq!(bench.count_in(Place::All), 2);
        deleted
            .restore(&mut bench.library)
            .expect("the folder comes back with the items");
        assert_eq!(bench.count_in(Place::Folder(parent)), 4);
        assert_eq!(bench.count_in(Place::Trash), 0);
    }

    #[test]
    fn what_arrives_after_the_question_stays_in_the_library() {
        for destination in [Destination::Library, Destination::Trash] {
            let mut bench = Workbench::new();
            let items = bench.add(&["crow.txt", "jay.txt", "magpie.txt"]);
            let birds = bench.create_folder("Birds", None);
            let posters = bench.create_folder("Posters", None);
            bench.put(&items[..1], birds);
            let asked = bench.content_of(birds).items;
            let inside = bench.create_folder("Songbirds", Some(birds));
            bench.put(&items[1..], inside);
            bench.put(&items[2..], posters);
            let deleted =
                delete(&mut bench.library, birds, destination, &asked).expect("the folder leaves");
            let expected = match destination {
                Destination::Library => Vec::new(),
                Destination::Trash => items[..1].to_vec(),
            };
            assert_eq!(deleted.trashed, expected);
            assert_eq!(deleted.late_in_inbox, 1);
            assert_eq!(bench.count_in(Place::Trash), expected.len());
            deleted
                .restore(&mut bench.library)
                .expect("the folder comes back with the items");
            assert_eq!(bench.count_in(Place::Folder(birds)), 3);
        }
    }

    #[test]
    fn what_arrives_while_the_items_are_checked_is_counted() {
        for destination in [Destination::Library, Destination::Trash] {
            let mut bench = Workbench::new();
            let items = bench.add(&["crow.txt", "jay.txt", "magpie.txt"]);
            let birds = bench.create_folder("Birds", None);
            bench.put(&items[..1], birds);
            let asked = bench.content_of(birds).items;
            let reader = bench.library.reader().expect("the library answers");
            let deletion =
                Deletion::read(&reader, birds, destination, &asked).expect("the folder is there");
            bench.put(&items[1..], birds);
            let deleted = deletion
                .finish(&mut bench.library, &asked)
                .expect("the folder leaves");
            assert_eq!(deleted.late_in_inbox, 2);
            assert!(!deleted.trashed.contains(&items[1]));
            assert_eq!(bench.count_in(Place::Trash), deleted.trashed.len());
        }
    }

    #[test]
    fn an_item_that_left_the_folder_after_the_question_stays() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let birds = bench.create_folder("Birds", None);
        bench.put(&items, birds);
        let asked = bench.content_of(birds).items;
        remove(&mut bench.library, &items[1..], birds).expect("the item leaves the folder");
        let deleted = delete(&mut bench.library, birds, Destination::Trash, &asked)
            .expect("the folder leaves");
        assert_eq!(deleted.trashed, items[..1]);
        assert_eq!(deleted.late_in_inbox, 0);
    }

    #[test]
    fn a_removal_that_fails_midway_puts_the_item_back_where_it_was() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let from_another_library = Workbench::new().add(&["toucan.txt"]);
        let (birds, black_birds) = (
            bench.create_folder("Birds", None),
            bench.create_folder("Black", None),
        );
        let posters = bench.create_folder("Posters", None);
        bench.put(&items, birds);
        bench.put(&items, black_birds);
        let link = |folder, items: &[ItemId]| FolderLink {
            folder,
            items: items.to_vec(),
        };
        let change = FolderChange {
            added: vec![link(posters, &items)],
            removed: vec![
                link(birds, &items),
                link(black_birds, &from_another_library),
            ],
        };
        assert!(change.apply(&mut bench.library).is_err());
        for item in items {
            assert_eq!(bench.folders_of(item), [birds, black_birds]);
        }
    }

    #[test]
    fn the_new_folder_is_dropped_if_it_cannot_be_filled() {
        let mut bench = Workbench::new();
        let from_another_library = Workbench::new().add(&["toucan.txt"]);
        let created = create_with(&mut bench.library, "Birds", |library, folder| {
            add(library, &from_another_library, folder)
        });
        assert!(created.is_err());
        assert!(bench.folder_names().is_empty());
    }

    #[test]
    fn the_folder_returns_and_no_item_leaves_if_trash_refuses_one() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let birds = bench.create_folder("Birds", None);
        bench.put(&items, birds);
        bench
            .library
            .move_to_trash(&items[1..])
            .expect("the item goes to Trash");
        assert!(delete_with_items(&mut bench.library, birds, &items).is_err());
        assert_eq!(bench.folder_names(), [("Birds".to_owned(), 0)]);
        assert_eq!(bench.count_in(Place::Folder(birds)), 1);
        assert_eq!(bench.count_in(Place::Trash), 1);
    }

    #[test]
    fn undo_still_puts_back_the_items_if_the_folder_already_returned() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let birds = bench.create_folder("Birds", None);
        bench.put(&items, birds);
        let deleted = bench.delete(birds, Destination::Trash);
        bench
            .library
            .restore_folder(birds)
            .expect("the folder comes back another way");
        deleted
            .restore(&mut bench.library)
            .expect("the items come back");
        assert_eq!(bench.count_in(Place::Folder(birds)), 2);
        assert_eq!(bench.count_in(Place::Trash), 0);
    }

    #[test]
    fn the_delete_question_counts_each_item_once() {
        let mut bench = Workbench::new();
        let items = bench.add(&["crow.txt", "magpie.txt"]);
        let parent = bench.create_folder("References", None);
        let child = bench.create_folder("Songbirds", Some(parent));
        bench.put(&items, parent);
        bench.put(&items[..1], child);
        assert_eq!(
            bench.content_of(parent),
            FolderContent {
                items: items.into_iter().collect(),
                folders: 1
            }
        );
        assert_eq!(bench.count_in(Place::All), 2);
    }

    #[test]
    fn folders_come_as_a_tree_with_each_level_in_alphabetical_order() {
        let mut bench = Workbench::new();
        let references = bench.create_folder("References", None);
        let birds = bench.create_folder("Pássaros", Some(references));
        bench.create_folder("Corvids", Some(birds));
        bench.create_folder("Cards", Some(references));
        bench.create_folder("Fonts", None);
        let expected = [
            ("Fonts", 0),
            ("References", 0),
            ("Cards", 1),
            ("Pássaros", 1),
            ("Corvids", 2),
        ]
        .map(|(name, depth)| (name.to_owned(), depth));
        assert_eq!(bench.folder_names(), expected);
    }
}
