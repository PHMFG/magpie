use std::sync::{Arc, LazyLock};

use gpui::{
    Context, Image, ImageFormat, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    WindowControlArea, div, img, px,
};
use rookery::tokens::{Estilo, espaco, texto};
use rookery::ui::{Botao, ComTema, Icone, Quebra, Tamanho, Texto, tinta};

use super::Tela;
use crate::endereco::APP;
use crate::marca::{DESENHO_DA_MOLDURA, LADO_DO_GLIFO};

static PEGA: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let desenho = include_bytes!("../../desenhos/pega.png");
    Arc::new(Image::from_bytes(ImageFormat::Png, desenho.to_vec()))
});

const PEGA_LARGURA: f32 = 792.0;
const PEGA_ALTURA: f32 = 1023.0;
const PEGA_TOPO: f32 = 48.0;
const LARGURA_DA_FRASE: f32 = 420.0;
const CELULA_DO_GLIFO: f32 = 5.0;
const NOME: Estilo = em_tamanho(texto::MARCA_MEDIA, 36.0);
const FRASE: &str =
    "Reúna aqui as suas imagens, vídeos, áudios, fontes e modelos 3D. Tudo fica neste Mac.";

struct Medidas {
    margem: f32,
    topo: f32,
    chamada: Estilo,
}

const LARGAS: Medidas = Medidas {
    margem: 72.0,
    topo: 96.0,
    chamada: em_tamanho(texto::MARCA_GRANDE, 88.0),
};
const COMPACTAS: Medidas = Medidas {
    margem: espaco::E24,
    topo: 72.0,
    chamada: em_tamanho(texto::MARCA_MEDIA, 40.0),
};

const fn em_tamanho(estilo: Estilo, tamanho: f32) -> Estilo {
    Estilo {
        tamanho,
        entre_letras: estilo.entre_letras * tamanho / estilo.tamanho,
        ..estilo
    }
}

pub fn desenhar(janela: &Window, cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let quebra = Quebra::da_largura(janela.viewport_size().width);
    let medidas = match quebra {
        Quebra::Compacta => &COMPACTAS,
        _ => &LARGAS,
    };
    let fundo = div()
        .relative()
        .size_full()
        .overflow_hidden()
        .bg(tinta(cx.tema().acento))
        .window_control_area(WindowControlArea::Drag);
    let fundo = match quebra {
        Quebra::Larga => fundo.child(pega()),
        _ => fundo,
    };
    fundo.child(
        div()
            .relative()
            .size_full()
            .px(px(medidas.margem))
            .pt(px(medidas.topo))
            .pb(px(medidas.margem))
            .flex()
            .flex_col()
            .justify_between()
            .child(marca(cx))
            .child(convite(medidas.chamada, cx)),
    )
}

fn pega() -> impl IntoElement {
    img(PEGA.clone())
        .absolute()
        .right(px(espaco::E16))
        .top(px(PEGA_TOPO))
        .w(px(PEGA_LARGURA))
        .h(px(PEGA_ALTURA))
}

fn marca(cx: &Context<Tela>) -> impl IntoElement + use<> {
    let branco = cx.tema().sobre_acento;
    let lado = px(CELULA_DO_GLIFO);
    let glifo = DESENHO_DA_MOLDURA.iter().fold(div(), |glifo, linha| {
        let celulas = (0..LADO_DO_GLIFO).rev().map(|coluna| {
            let celula = div().size(lado);
            if linha >> coluna & 1 == 1 {
                celula.bg(tinta(branco))
            } else {
                celula
            }
        });
        glifo.child(div().flex().children(celulas))
    });
    div()
        .flex()
        .items_center()
        .gap(px(espaco::E12))
        .child(glifo)
        .child(Texto::novo(APP, NOME).cor(branco))
}

fn convite(chamada: Estilo, cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let branco = cx.tema().sobre_acento;
    let linhas = ["guarde tudo", "o que brilha"]
        .map(|linha| div().child(Texto::novo(linha, chamada).cor(branco)));
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(espaco::E24))
        .child(div().flex().flex_col().children(linhas))
        .child(
            div()
                .max_w(px(LARGURA_DA_FRASE))
                .child(Texto::novo(FRASE, texto::CORPO_GRANDE).cor(branco)),
        )
        .child(
            Botao::novo("escolher", "Escolher arquivos")
                .icone(Icone::Importar)
                .tamanho(Tamanho::Grande)
                .ao_clicar(cx.listener(|tela, _, janela, cx| tela.escolher_arquivos(janela, cx))),
        )
}
