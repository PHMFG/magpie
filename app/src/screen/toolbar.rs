use gpui::{Context, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::pluralize;
use rookery::tokens::{space, text};
use rookery::ui::{Icon, IconButton, Label, SegmentedControl, Slider, ThemeExt, ViewMode};

use super::Screen;
use crate::snapshot::Snapshot;

pub const INITIAL_COLUMN: f32 = 180.0;
const MIN_COLUMN: f32 = 120.0;
const MAX_COLUMN: f32 = 320.0;
const COLUMN_STEP: f32 = 10.0;
const SIZE_SLIDER_WIDTH: f32 = 96.0;
const VIEWS: [ViewMode; 2] = [ViewMode::Mosaic, ViewMode::List];

pub fn title(snapshot: &Snapshot, cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let items = pluralize(snapshot.list.count(), "item", "itens");
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_baseline()
        .gap(px(space::S8))
        .px(px(space::S8))
        .child(Label::new(snapshot.title.clone(), text::TITLE_SMALL).truncated())
        .child(Label::new(items, text::LABEL_SMALL).color(cx.theme().text.weak))
}

pub fn size_slider(column: f32, cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let slider = Slider::new(
        "tamanho",
        "Tamanho das miniaturas",
        column,
        MIN_COLUMN..=MAX_COLUMN,
    )
    .step(COLUMN_STEP)
    .describe(|points| format!("{points:.0} pontos"))
    .on_change(cx.processor(|screen, column_width, _, cx| {
        screen
            .mosaic
            .update(cx, |mosaic, cx| mosaic.set_column_width(column_width, cx));
        cx.notify();
    }));
    div().flex_none().w(px(SIZE_SLIDER_WIDTH)).child(slider)
}

pub fn show_sidebar_button(cx: &mut Context<Screen>) -> IconButton {
    IconButton::new("abrir-barra", Icon::Sidebar, "Mostrar a barra")
        .on_click(cx.listener(|screen, _, window, cx| screen.toggle_sidebar(window, cx)))
}

pub fn view_switch(view: ViewMode, cx: &mut Context<Screen>) -> SegmentedControl {
    let current = VIEWS
        .iter()
        .position(|option| *option == view)
        .unwrap_or_default();
    SegmentedControl::new("vista", "Vista", current)
        .option_with_icon(Icon::Mosaic, "Mosaico")
        .option_with_icon(Icon::List, "Lista")
        .on_choose(cx.processor(|screen, escolhida: usize, _, cx| {
            screen.mosaic.update(cx, |mosaic, cx| {
                mosaic.set_view(VIEWS[escolhida], cx);
            });
            cx.notify();
        }))
}
