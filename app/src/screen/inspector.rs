use gpui::{Div, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::{format_bytes, format_number, pluralize};
use rookery::tokens::{space, text};
use rookery::ui::{Label, PropertyRow};

use crate::place::Place;
use crate::snapshot::{Counts, Snapshot};

const RETENTION_NOTE: &str =
    "An item is deleted permanently 30 days after it gets here. What a page uses is not deleted.";

pub fn summary(
    snapshot: &Snapshot,
    counts: Option<&Counts>,
    selected: usize,
) -> impl IntoElement + use<> {
    let column = div().flex().flex_col().gap(px(space::S2));
    if selected > 0 {
        let message = pluralize(selected, "item selected", "items selected");
        return with_retention_note(
            column.child(Label::new(message, text::TITLE_SMALL)),
            snapshot.place,
        );
    }
    let column = column
        .child(Label::new(snapshot.title.clone(), text::TITLE_SMALL).truncated())
        .child(PropertyRow::new(
            "items",
            "Items",
            format_number(snapshot.list.count()),
        ));
    match (snapshot.place, counts) {
        (Place::All, Some(counts)) => {
            column.child(PropertyRow::new("size", "Size", format_bytes(counts.bytes)))
        }
        _ => with_retention_note(column, snapshot.place),
    }
}

fn with_retention_note(column: Div, place: Place) -> Div {
    match place {
        Place::Trash => column.child(
            div()
                .pt(px(space::S8))
                .child(Label::new(RETENTION_NOTE, text::LABEL_SMALL)),
        ),
        _ => column,
    }
}
