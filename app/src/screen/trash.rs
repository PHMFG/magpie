use gpui::{Context, IntoElement, Window};
use rookery::cli::pluralize;
use rookery::ui::{Button, Dialog, Emphasis, EmptyState, Icon, IconButton, Notice};

use super::Screen;
use super::menu::on_screen;
use super::moved::MovedItems;
use crate::place::Place;
use crate::trash::{TrashOutcome, Usage, put_back_remaining, trash_if_unused};

pub const MOVE_TO_TRASH: &str = "Mover para a lixeira";
pub const PUT_BACK: &str = "Trazer de volta";
const NOTHING_SELECTED: &str = "Escolha um item antes.";

impl Screen {
    pub(super) fn trash_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sequences = self.selected(cx);
        if sequences.is_empty() || self.place == Place::Trash {
            return;
        }
        self.write(
            window,
            cx,
            move |library| {
                let moved = MovedItems::find(library, sequences)?;
                let outcome = trash_if_unused(library, &moved.items)?;
                Ok((moved, outcome))
            },
            |screen, (moved, outcome), window, cx| match outcome {
                TrashOutcome::Moved => screen.offer_trash_undo(moved, window, cx),
                TrashOutcome::InUse(usage) => screen.ask_about_usage(moved, usage, window, cx),
            },
        );
    }

    pub(super) fn refuse_in_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let notice = Notice::new("A lixeira só recebe itens da biblioteca.");
        self.show_notice(notice, window, cx);
    }

    fn ask_about_usage(
        &mut self,
        moved: MovedItems,
        usage: Usage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let question = format!("Mover {} para a lixeira?", moved.count_label());
        let message = describe_usage(moved.items.len(), usage);
        self.ask(
            |cx| Dialog::new(question, message, MOVE_TO_TRASH, cx),
            move |screen, window, cx| screen.trash_even_if_used(moved.clone(), window, cx),
            window,
            cx,
        );
    }

    fn trash_even_if_used(
        &mut self,
        moved: MovedItems,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = moved.items.clone();
        self.write(
            window,
            cx,
            move |library| library.move_to_trash(&items),
            |screen, (), window, cx| screen.offer_trash_undo(moved, window, cx),
        );
    }

    fn offer_trash_undo(&mut self, moved: MovedItems, window: &mut Window, cx: &mut Context<Self>) {
        let message = format!("{} na lixeira.", moved.count_label());
        self.leaving = moved.sequences;
        let items = moved.items;
        let undo = on_screen(cx, move |screen, window, cx| {
            let items = items.clone();
            screen.write(
                window,
                cx,
                move |library| put_back_remaining(library, &items),
                |_, (), _, _| {},
            );
        });
        self.show_notice(Notice::new(message).offer("Desfazer", undo), window, cx);
    }

    pub(super) fn put_back_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sequences = self.selected(cx);
        if sequences.is_empty() || self.place != Place::Trash {
            return;
        }
        self.write(
            window,
            cx,
            move |library| {
                let moved = MovedItems::find(library, sequences)?;
                library.restore_from_trash(&moved.items)?;
                Ok(moved)
            },
            |screen, moved, window, cx| {
                let message = format!("{} de volta.", moved.count_label());
                screen.leaving = moved.sequences;
                screen.show_notice(Notice::new(message), window, cx);
            },
        );
    }
}

fn describe_usage(moved: usize, usage: Usage) -> String {
    let pages = pluralize(usage.pages, "página", "páginas");
    let position = match (moved, usage.items) {
        (1, _) => format!("Ele aparece em {pages}."),
        (_, 1) => format!("Um deles aparece em {pages}."),
        (all, used) if all == used => format!("Eles aparecem em {pages}."),
        (_, used) => format!("{used} deles aparecem em {pages}."),
    };
    format!("{position} A lixeira não tira nada das páginas.")
}

pub fn trash_button(selected: usize, cx: &mut Context<Screen>) -> IconButton {
    let button = IconButton::new("lixeira", Icon::Trash, MOVE_TO_TRASH).shortcut("⌫");
    if selected == 0 {
        button.disabled(NOTHING_SELECTED)
    } else {
        button.on_click(cx.listener(|screen, _, window, cx| screen.trash_selected(window, cx)))
    }
}

pub fn put_back_button(selected: usize, cx: &mut Context<Screen>) -> Button {
    let button = Button::new("trazer", PUT_BACK)
        .emphasis(Emphasis::Primary)
        .icon(Icon::Undo);
    if selected == 0 {
        button.disabled(NOTHING_SELECTED)
    } else {
        button.on_click(cx.listener(|screen, _, window, cx| screen.put_back_selected(window, cx)))
    }
}

pub fn empty_state() -> impl IntoElement {
    EmptyState::new(
        Icon::Trash,
        "Lixeira vazia",
        "O que você excluir fica aqui por 30 dias.",
    )
}
