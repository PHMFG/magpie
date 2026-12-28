use std::collections::HashSet;

use rookery::store::{CleanupSummary, Error, ItemId, Library, Reader, TRASH_RETENTION};

use crate::place::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub items: usize,
    pub pages: usize,
}

pub enum TrashOutcome {
    Moved,
    InUse(Usage),
}

pub fn trash_if_unused(library: &mut Library, items: &[ItemId]) -> Result<TrashOutcome, Error> {
    let usage = count_usage(&library.reader()?, items)?;
    if usage.items > 0 {
        return Ok(TrashOutcome::InUse(usage));
    }
    library.move_to_trash(items)?;
    Ok(TrashOutcome::Moved)
}

pub fn put_back_remaining(library: &mut Library, items: &[ItemId]) -> Result<(), Error> {
    let trashed: HashSet<ItemId> = library
        .reader()?
        .item_ids(&Place::Trash.query())?
        .into_iter()
        .collect();
    let remaining: Vec<ItemId> = items
        .iter()
        .copied()
        .filter(|item| trashed.contains(item))
        .collect();
    if remaining.is_empty() {
        return Ok(());
    }
    library.restore_from_trash(&remaining)
}

pub fn empty_expired(library: &mut Library) -> Result<CleanupSummary, Error> {
    library.empty_trash(TRASH_RETENTION)
}

fn count_usage(reader: &Reader, items: &[ItemId]) -> Result<Usage, Error> {
    let mut used = 0;
    let mut pages = HashSet::new();
    for item in items {
        let usages = reader.usages(*item)?;
        used += usize::from(!usages.is_empty());
        pages.extend(usages.into_iter().map(|usage| (usage.app, usage.document)));
    }
    Ok(Usage {
        items: used,
        pages: pages.len(),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rookery::store::{Author, ItemId, Library, Query, Rating};
    use tempfile::TempDir;

    use super::{TrashOutcome, Usage, empty_expired, trash_if_unused};
    use crate::location::author;
    use crate::place::Place;

    fn with_items(count: usize) -> (TempDir, Library, Vec<ItemId>) {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = Library::open_or_create(place.path().join("library"), author())
            .expect("the folder is new");
        let items = (0..count)
            .map(|number| {
                let file = place.path().join(format!("{number}.txt"));
                std::fs::write(&file, number.to_string()).expect("the folder accepts writes");
                library.add(&file).expect("the file is added").item()
            })
            .collect();
        (place, library, items)
    }

    fn use_on_page(library: &Library, page: &str, items: &[ItemId]) {
        Library::open(library.folder(), Author::screen("notebook"))
            .and_then(|mut notebook| notebook.set_usages(page, items))
            .expect("the other app reports the use");
    }

    fn trashed(library: &Library) -> usize {
        count(library, &Place::Trash.query())
    }

    fn count(library: &Library, query: &Query) -> usize {
        library
            .reader()
            .and_then(|reader| reader.count(query))
            .expect("the library answers")
    }

    #[test]
    fn an_item_in_use_says_on_how_many_pages_and_stays() {
        let (_temp_dir, mut library, items) = with_items(3);
        use_on_page(&library, "Trip.md", &items[..2]);
        use_on_page(&library, "Birds.md", &items[..1]);
        let outcome = trash_if_unused(&mut library, &items).expect("the library answers");
        let expected = Usage { items: 2, pages: 2 };
        assert!(matches!(outcome, TrashOutcome::InUse(usage) if usage == expected));
        assert_eq!(trashed(&library), 0);
    }

    #[test]
    fn a_page_still_shows_an_item_that_is_in_the_trash() {
        let (_temp_dir, mut library, items) = with_items(1);
        use_on_page(&library, "Trip.md", &items);
        library
            .move_to_trash(&items)
            .expect("the item goes to Trash");
        let cleanup = library
            .empty_trash(Duration::ZERO)
            .expect("the cleanup runs");
        assert_eq!((cleanup.items, cleanup.in_use), (0, 1));
        let original = library
            .original_path(items[0])
            .expect("the item has an original");
        assert_eq!(std::fs::read(original).expect("the original opens"), b"0");
    }

    #[test]
    fn what_was_just_trashed_waits_out_the_retention() {
        let (_temp_dir, mut library, items) = with_items(2);
        assert!(matches!(
            trash_if_unused(&mut library, &items),
            Ok(TrashOutcome::Moved)
        ));
        let cleanup = empty_expired(&mut library).expect("the cleanup runs");
        assert_eq!(cleanup.items, 0);
        assert_eq!(trashed(&library), 2);
    }

    #[test]
    fn putting_back_restores_folder_tag_note_and_rating() {
        let (_temp_dir, mut library, items) = with_items(1);
        let folder = library
            .create_folder("Birds", None)
            .expect("the folder is created");
        library
            .add_to_folder(&items, folder)
            .and_then(|()| library.add_tags(&items, &["blue"]))
            .and_then(|()| library.set_note(items[0], "seen in the park"))
            .and_then(|()| library.set_rating(&items, Rating::MAX))
            .expect("the data is written");
        let read = |library: &Library| {
            let reader = library.reader().expect("the library opens");
            let details = reader.details(items[0]).expect("the item exists");
            (details.folders, details.tags, details.note, details.rating)
        };
        let before = read(&library);
        library
            .move_to_trash(&items)
            .and_then(|()| library.restore_from_trash(&items))
            .expect("the item goes and comes back");
        assert_eq!(read(&library), before);
        assert_eq!(count(&library, &Query::default()), 1);
    }
}
