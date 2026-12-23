use gpui::{Context, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::contar;
use rookery::tokens::{espaco, texto};
use rookery::ui::{BotaoDeIcone, ComTema, Deslizante, Icone, Segmentado, Texto, Vista};

use super::Tela;
use crate::retrato::Retrato;

pub const COLUNA_INICIAL: f32 = 180.0;
const MENOR_COLUNA: f32 = 120.0;
const MAIOR_COLUNA: f32 = 320.0;
const PASSO_DA_COLUNA: f32 = 10.0;
const LARGURA_DO_TAMANHO: f32 = 96.0;
const VISTAS: [Vista; 2] = [Vista::Mosaico, Vista::Lista];

pub fn titulo(retrato: &Retrato, cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let itens = contar(retrato.lista.quantos(), "item", "itens");
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_baseline()
        .gap(px(espaco::E8))
        .px(px(espaco::E8))
        .child(Texto::novo(retrato.titulo.clone(), texto::TITULO_PEQUENO).cortado())
        .child(Texto::novo(itens, texto::ROTULO_PEQUENO).cor(cx.tema().texto.fraco))
}

pub fn tamanho(coluna: f32, cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let deslizante = Deslizante::novo(
        "tamanho",
        "Tamanho das miniaturas",
        coluna,
        MENOR_COLUNA..=MAIOR_COLUNA,
    )
    .passo(PASSO_DA_COLUNA)
    .dizer(|pontos| format!("{pontos:.0} pontos"))
    .ao_mudar(cx.processor(|tela, minima, _, cx| {
        tela.mosaico
            .update(cx, |mosaico, cx| mosaico.trocar_coluna(minima, cx));
        cx.notify();
    }));
    div()
        .flex_none()
        .w(px(LARGURA_DO_TAMANHO))
        .child(deslizante)
}

pub fn abrir_barra(cx: &mut Context<Tela>) -> BotaoDeIcone {
    BotaoDeIcone::novo("abrir-barra", Icone::Barra, "Mostrar a barra")
        .ao_clicar(cx.listener(|tela, _, janela, cx| tela.alternar_barra(janela, cx)))
}

pub fn vista(vista: Vista, cx: &mut Context<Tela>) -> Segmentado {
    let atual = VISTAS
        .iter()
        .position(|opcao| *opcao == vista)
        .unwrap_or_default();
    Segmentado::novo("vista", "Vista", atual)
        .opcao_com_icone(Icone::Mosaico, "Mosaico")
        .opcao_com_icone(Icone::Lista, "Lista")
        .ao_escolher(cx.processor(|tela, escolhida: usize, _, cx| {
            tela.mosaico.update(cx, |mosaico, cx| {
                mosaico.trocar_vista(VISTAS[escolhida], cx);
            });
            cx.notify();
        }))
}
