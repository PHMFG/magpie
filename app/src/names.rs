use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};

use rookery::cli::format_bytes;
use rookery::store::{ChangeKind, Error, ItemDetails, ItemId, Reader, Sequence, format_day};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caption {
    pub name: String,
    pub format: String,
    pub dimensions: String,
    pub size: String,
    pub added: String,
}

impl Caption {
    fn from_details(details: &ItemDetails) -> Self {
        Self {
            name: without_extension(&details.name, &details.format).to_owned(),
            format: details.format.to_uppercase(),
            dimensions: dimensions(details.width, details.height),
            size: format_bytes(details.bytes),
            added: format_day(details.added_at).unwrap_or_default(),
        }
    }
}

#[derive(Default)]
pub struct CaptionCache {
    known: RwLock<HashMap<Sequence, Caption>>,
    seen: AtomicU64,
}

impl CaptionCache {
    pub fn caption(&self, sequence: Sequence) -> Option<Caption> {
        let known = self.known.read().unwrap_or_else(PoisonError::into_inner);
        known.get(&sequence).cloned()
    }

    pub fn learn(&self, reader: &Reader, sequence: Sequence) -> Result<(), Error> {
        if self.caption(sequence).is_some() {
            return Ok(());
        }
        self.record(&reader.details(reader.item_id(sequence)?)?);
        Ok(())
    }

    pub fn catch_up(&self, reader: &Reader) -> Result<u64, Error> {
        let now = reader.last_change()?;
        let before = self.seen.swap(now, Ordering::AcqRel);
        if before == now || self.is_empty() {
            return Ok(now);
        }
        let changes = reader.changes_since(before)?;
        if changes
            .iter()
            .any(|change| change.kind == ChangeKind::RolledBack)
        {
            self.reload_all(reader)?;
            return Ok(now);
        }
        let changed: HashSet<ItemId> = changes.iter().filter_map(|change| change.item).collect();
        for item in changed {
            match reader.details(item) {
                Ok(details) if self.caption(details.sequence).is_some() => self.record(&details),
                Ok(_) | Err(Error::ItemNotFound) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(now)
    }

    fn is_empty(&self) -> bool {
        self.known
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    fn record(&self, details: &ItemDetails) {
        self.known
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(details.sequence, Caption::from_details(details));
    }

    fn reload_all(&self, reader: &Reader) -> Result<(), Error> {
        let old = std::mem::take(&mut *self.known.write().unwrap_or_else(PoisonError::into_inner));
        for sequence in old.into_keys() {
            match self.learn(reader, sequence) {
                Ok(()) | Err(Error::ItemNotFound) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

fn dimensions(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return String::new();
    }
    format!("{width} × {height}")
}

fn without_extension<'a>(name: &'a str, format: &str) -> &'a str {
    match name.rsplit_once('.') {
        Some((before, extension))
            if !before.is_empty() && extension.eq_ignore_ascii_case(format) =>
        {
            before
        }
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::without_extension;

    #[test]
    fn only_the_format_extension_leaves_the_name() {
        assert_eq!(without_extension("cat.PNG", "png"), "cat");
        assert_eq!(without_extension("relatório v1.2", "pdf"), "relatório v1.2");
        assert_eq!(without_extension(".png", "png"), ".png");
        assert_eq!(without_extension("foto.final.jpg", "jpg"), "foto.final");
    }
}
