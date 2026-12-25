use gpui::{Div, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::{contar, escrever_bytes, escrever_numero};
use rookery::tokens::{space, text};
use rookery::ui::{Label, PropertyRow};

use crate::place::Place;
use crate::snapshot::{Counts, Snapshot};

const RETENTION_NOTE: &str =
    "Um item some de vez 30 dias depois de vir para cá. O que uma página usa não some.";

pub fn summary(
    snapshot: &Snapshot,
    counts: Option<&Counts>,
    selected: usize,
) -> impl IntoElement + use<> {
    let column = div().flex().flex_col().gap(px(space::S2));
    if selected > 0 {
        let message = contar(selected, "item escolhido", "itens escolhidos");
        return with_retention_note(
            column.child(Label::new(message, text::TITLE_SMALL)),
            snapshot.place,
        );
    }
    let column = column
        .child(Label::new(snapshot.title.clone(), text::TITLE_SMALL).truncated())
        .child(PropertyRow::new(
            "itens",
            "Itens",
            escrever_numero(snapshot.list.count()),
        ));
    match (snapshot.place, counts) {
        (Place::All, Some(counts)) => column.child(PropertyRow::new(
            "peso",
            "Peso",
            escrever_bytes(counts.bytes),
        )),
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
