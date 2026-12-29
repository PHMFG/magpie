use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use gpui::Bounds;
use rookery::store::{ItemEntry, Reader, Sequence};
use rookery::tokens::{Color, neutral};
use rookery::ui::{Photo, Selection, Tile, TileSource};

use crate::columns;
use crate::names::{Caption, CaptionCache};

const BLANK_TILE: Tile = Tile {
    width: 1.0,
    height: 1.0,
    color: neutral::N300,
};

pub struct ItemList {
    entries: Vec<ItemEntry>,
    names: Arc<CaptionCache>,
    reader: Mutex<Reader>,
}

impl ItemList {
    pub fn new(entries: Vec<ItemEntry>, names: Arc<CaptionCache>, reader: Reader) -> Self {
        Self {
            entries,
            names,
            reader: Mutex::new(reader),
        }
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn sequence(&self, index: usize) -> Option<Sequence> {
        self.entries.get(index).map(|entry| entry.sequence)
    }

    pub fn position(&self, sequence: Sequence) -> Option<usize> {
        self.sequences().position(|listed| listed == sequence)
    }

    pub fn photo(&self, index: usize) -> Photo {
        let Tile {
            width,
            height,
            color,
        } = self.tile(index);
        Photo::new(self.name(index), color, Bounds::default(), height / width)
    }

    pub fn selected_sequences(&self, selection: &Selection) -> HashSet<Sequence> {
        selection
            .indices()
            .filter_map(|position| self.entries.get(position))
            .map(|entry| entry.sequence)
            .collect()
    }

    pub fn selection_of(&self, items: &HashSet<Sequence>) -> Selection {
        let mut selection = Selection::none();
        if items.is_empty() {
            return selection;
        }
        for (position, entry) in self.entries.iter().enumerate() {
            if items.contains(&entry.sequence) {
                selection.add_range(position..position + 1);
            }
        }
        selection
    }

    pub fn lost_only(&self, leaving: &HashSet<Sequence>, new: &Self) -> bool {
        self.sequences()
            .filter(|sequence| !leaving.contains(sequence))
            .eq(new.sequences())
    }

    fn sequences(&self) -> impl Iterator<Item = Sequence> {
        self.entries.iter().map(|entry| entry.sequence)
    }

    fn caption(&self, index: usize) -> Caption {
        self.entries
            .get(index)
            .and_then(|entry| self.names.caption(entry.sequence))
            .unwrap_or_default()
    }
}

impl TileSource for ItemList {
    fn total(&self) -> usize {
        self.entries.len()
    }

    fn tile(&self, index: usize) -> Tile {
        match self.entries.get(index) {
            Some(entry) if entry.width > 0 && entry.height > 0 => {
                let [red, green, blue] = entry.color;
                Tile {
                    width: f32::from(entry.width),
                    height: f32::from(entry.height),
                    color: Color::hex(u32::from_be_bytes([0, red, green, blue])),
                }
            }
            _ => BLANK_TILE,
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        let sequence = self.entries.get(index)?.sequence;
        let reader = self.reader.lock().ok()?;
        self.names.learn(&reader, sequence).ok()?;
        reader.thumbnail(sequence).ok()?
    }

    fn name(&self, index: usize) -> String {
        self.caption(index).name
    }

    fn format(&self, index: usize) -> String {
        self.caption(index).format
    }

    fn data(&self, index: usize, column: usize) -> String {
        columns::cell(&self.caption(index), column).to_owned()
    }
}

pub struct NoItems;

impl TileSource for NoItems {
    fn total(&self) -> usize {
        0
    }

    fn tile(&self, _: usize) -> Tile {
        BLANK_TILE
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use rookery::store::{Library, Query};

    use super::{CaptionCache, ItemList};
    use crate::location::author;

    #[test]
    fn losing_one_item_is_not_the_same_as_losing_another() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = Library::open_or_create(place.path().join("library"), author())
            .expect("the folder is new");
        for name in ["crow", "jay", "magpie"] {
            let file = place.path().join(name);
            std::fs::write(&file, name).expect("the temporary folder accepts writes");
            library.add(&file).expect("the file is added");
        }
        let all = library
            .reader()
            .and_then(|reader| reader.find(&Query::default()))
            .expect("the library answers");
        let list = |chosen: &[usize]| {
            let entries = chosen.iter().map(|position| all[*position]).collect();
            let reader = library.reader().expect("the library opens");
            ItemList::new(entries, Arc::<CaptionCache>::default(), reader)
        };
        let leaving = |chosen: &[usize]| -> HashSet<_> {
            chosen
                .iter()
                .map(|position| all[*position].sequence)
                .collect()
        };
        let before = list(&[0, 1, 2]);
        assert!(before.lost_only(&leaving(&[0]), &list(&[1, 2])));
        assert!(!before.lost_only(&leaving(&[0]), &list(&[0, 2])));
        assert!(!before.lost_only(&leaving(&[0, 1]), &list(&[1, 2])));
        assert!(!before.lost_only(&leaving(&[0]), &list(&[2, 1])));
    }
}
