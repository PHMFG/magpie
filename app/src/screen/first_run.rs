use std::sync::{Arc, LazyLock};

use gpui::{
    Context, Image, ImageFormat, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    WindowControlArea, div, img, px,
};
use rookery::tokens::{TypeStyle, space, text};
use rookery::ui::{Breakpoint, Button, ButtonSize, Icon, Label, ThemeExt, to_hsla};

use super::Screen;
use crate::brand::{FRAME_PATTERN, GLYPH_SIDE};
use crate::location::APP;

static BIRD: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let drawing = include_bytes!("../../drawings/magpie.png");
    Arc::new(Image::from_bytes(ImageFormat::Png, drawing.to_vec()))
});

const BIRD_WIDTH: f32 = 792.0;
const BIRD_HEIGHT: f32 = 1023.0;
const BIRD_TOP: f32 = 48.0;
const INTRO_WIDTH: f32 = 420.0;
const GLYPH_CELL: f32 = 5.0;
const WORDMARK_STYLE: TypeStyle = at_size(text::BRAND_MEDIUM, 36.0);
const INTRO: &str =
    "Reúna aqui as suas imagens, vídeos, áudios, fontes e modelos 3D. Tudo fica neste Mac.";

struct Measures {
    margin: f32,
    top: f32,
    headline: TypeStyle,
}

const WIDE: Measures = Measures {
    margin: 72.0,
    top: 96.0,
    headline: at_size(text::BRAND_LARGE, 88.0),
};
const COMPACT: Measures = Measures {
    margin: space::S24,
    top: 72.0,
    headline: at_size(text::BRAND_MEDIUM, 40.0),
};

const fn at_size(style: TypeStyle, size: f32) -> TypeStyle {
    TypeStyle {
        size,
        letter_spacing: style.letter_spacing * size / style.size,
        ..style
    }
}

pub fn draw(window: &Window, cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let breakpoint = Breakpoint::from_width(window.viewport_size().width);
    let measures = match breakpoint {
        Breakpoint::Compact => &COMPACT,
        _ => &WIDE,
    };
    let background = div()
        .relative()
        .size_full()
        .overflow_hidden()
        .bg(to_hsla(cx.theme().accent))
        .window_control_area(WindowControlArea::Drag);
    let background = match breakpoint {
        Breakpoint::Wide => background.child(bird()),
        _ => background,
    };
    background.child(
        div()
            .relative()
            .size_full()
            .px(px(measures.margin))
            .pt(px(measures.top))
            .pb(px(measures.margin))
            .flex()
            .flex_col()
            .justify_between()
            .child(brand(cx))
            .child(invitation(measures.headline, cx)),
    )
}

fn bird() -> impl IntoElement {
    img(BIRD.clone())
        .absolute()
        .right(px(space::S16))
        .top(px(BIRD_TOP))
        .w(px(BIRD_WIDTH))
        .h(px(BIRD_HEIGHT))
}

fn brand(cx: &Context<Screen>) -> impl IntoElement + use<> {
    let white = cx.theme().on_accent;
    let side = px(GLYPH_CELL);
    let glyph = FRAME_PATTERN.iter().fold(div(), |glyph, row| {
        let cells = (0..GLYPH_SIDE).rev().map(|column| {
            let cell = div().size(side);
            if row >> column & 1 == 1 {
                cell.bg(to_hsla(white))
            } else {
                cell
            }
        });
        glyph.child(div().flex().children(cells))
    });
    div()
        .flex()
        .items_center()
        .gap(px(space::S12))
        .child(glyph)
        .child(Label::new(APP, WORDMARK_STYLE).color(white))
}

fn invitation(headline: TypeStyle, cx: &mut Context<Screen>) -> impl IntoElement + use<> {
    let white = cx.theme().on_accent;
    let rows = ["guarde tudo", "o que brilha"]
        .map(|row| div().child(Label::new(row, headline).color(white)));
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(space::S24))
        .child(div().flex().flex_col().children(rows))
        .child(
            div()
                .max_w(px(INTRO_WIDTH))
                .child(Label::new(INTRO, text::BODY_LARGE).color(white)),
        )
        .child(
            Button::new("escolher", "Escolher arquivos")
                .icon(Icon::Import)
                .size(ButtonSize::Large)
                .on_click(cx.listener(|screen, _, window, cx| screen.choose_files(window, cx))),
        )
}
