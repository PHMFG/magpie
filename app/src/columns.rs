use rookery::ui::ListColumn;

use crate::names::Caption;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Format,
    Dimensions,
    Size,
    Added,
}

const COLUMNS: [Column; 4] = [
    Column::Format,
    Column::Dimensions,
    Column::Size,
    Column::Added,
];

impl Column {
    fn heading(self) -> ListColumn {
        match self {
            Self::Format => ListColumn::new("Format", 56.0),
            Self::Dimensions => ListColumn::new("Dimensions", 96.0).number(),
            Self::Size => ListColumn::new("Size", 72.0).number(),
            Self::Added => ListColumn::new("Added", 88.0).number(),
        }
    }

    fn text(self, caption: &Caption) -> &str {
        match self {
            Self::Format => &caption.format,
            Self::Dimensions => &caption.dimensions,
            Self::Size => &caption.size,
            Self::Added => &caption.added,
        }
    }
}

pub fn headings() -> impl Iterator<Item = ListColumn> {
    COLUMNS.into_iter().map(Column::heading)
}

pub fn cell(caption: &Caption, position: usize) -> &str {
    COLUMNS
        .get(position)
        .map_or("", |column| column.text(caption))
}
