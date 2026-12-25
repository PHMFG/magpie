use std::collections::HashSet;
use std::sync::Arc;

use gpui::App;
use rookery::cli::pluralize;
use rookery::store::{Error, ItemId, Library, Sequence};

use super::{Screen, ScreenState};

#[derive(Clone)]
pub struct MovedItems {
    pub sequences: HashSet<Sequence>,
    pub items: Arc<[ItemId]>,
}

impl MovedItems {
    pub fn find(library: &Library, sequences: HashSet<Sequence>) -> Result<Self, Error> {
        let reader = library.reader()?;
        let items = sequences
            .iter()
            .map(|sequence| reader.item_id(*sequence))
            .collect::<Result<_, Error>>()?;
        Ok(Self { sequences, items })
    }

    pub fn count_label(&self) -> String {
        pluralize(self.items.len(), "item", "itens")
    }
}

impl Screen {
    pub(super) fn selected(&self, cx: &App) -> HashSet<Sequence> {
        match &self.state {
            ScreenState::Open(snapshot) => snapshot
                .list
                .selected_sequences(self.mosaic.read(cx).selection()),
            _ => HashSet::new(),
        }
    }
}
