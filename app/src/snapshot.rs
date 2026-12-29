use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use rookery::store::{Error, FolderId, Reader};
use rookery::ui::ViewMode;

use crate::folders::FolderTree;
use crate::list::ItemList;
use crate::names::CaptionCache;
use crate::place::Place;
use crate::views;

pub struct Snapshot {
    pub seen: u64,
    pub place: Place,
    pub title: String,
    pub view: ViewMode,
    pub list: Arc<ItemList>,
    pub folders: FolderTree,
}

impl Snapshot {
    pub fn read(folder: &Path, requested: Place, names: Arc<CaptionCache>) -> Result<Self, Error> {
        let reader = Reader::open(folder)?;
        let seen = names.catch_up(&reader)?;
        let folders = FolderTree::read(&reader)?;
        let (place, title) = existing_place(requested, &folders);
        let view = views::remembered(&reader, place)?;
        let entries = reader.find(&place.query())?;
        Ok(Self {
            seen,
            place,
            title,
            view,
            list: Arc::new(ItemList::new(entries, names, reader)),
            folders,
        })
    }
}

pub struct Counts {
    pub all: usize,
    pub inbox: usize,
    pub untagged: usize,
    pub trash: usize,
    pub folders: HashMap<FolderId, usize>,
    pub bytes: u64,
}

impl Counts {
    pub fn read(folder: &Path) -> Result<Self, Error> {
        let reader = Reader::open(folder)?;
        let count = |place: Place| reader.count(&place.query());
        let folders = reader
            .folders()?
            .into_iter()
            .map(|folder| Ok((folder.id, count(Place::Folder(folder.id))?)))
            .collect::<Result<_, Error>>()?;
        Ok(Self {
            all: count(Place::All)?,
            inbox: count(Place::Inbox)?,
            untagged: count(Place::Untagged)?,
            trash: count(Place::Trash)?,
            folders,
            bytes: reader.summary()?.bytes,
        })
    }

    pub fn of_place(&self, place: Place) -> Option<usize> {
        match place {
            Place::All => Some(self.all),
            Place::Inbox => Some(self.inbox),
            Place::Recent => None,
            Place::Untagged => Some(self.untagged),
            Place::Trash => Some(self.trash),
            Place::Folder(folder) => self.folders.get(&folder).copied(),
        }
    }
}

fn existing_place(requested: Place, folders: &FolderTree) -> (Place, String) {
    let title = match requested {
        Place::All => "All",
        Place::Inbox => "Inbox",
        Place::Recent => "Recent",
        Place::Untagged => "Untagged",
        Place::Trash => "Trash",
        Place::Folder(id) => match folders.find(id) {
            Some(folder) => &folder.name,
            None => return existing_place(Place::All, folders),
        },
    };
    (requested, title.to_owned())
}
