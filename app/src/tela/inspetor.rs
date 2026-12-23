use gpui::{Div, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::{contar, escrever_bytes, escrever_numero};
use rookery::tokens::{espaco, texto};
use rookery::ui::{Propriedade, Texto};

use crate::lugar::Lugar;
use crate::retrato::{Contagens, Retrato};

const PRAZO: &str =
    "Um item some de vez 30 dias depois de vir para cá. O que uma página usa não some.";

pub fn resumo(
    retrato: &Retrato,
    contagens: Option<&Contagens>,
    escolhidos: usize,
) -> impl IntoElement + use<> {
    let coluna = div().flex().flex_col().gap(px(espaco::E2));
    if escolhidos > 0 {
        let frase = contar(escolhidos, "item escolhido", "itens escolhidos");
        return com_prazo(
            coluna.child(Texto::novo(frase, texto::TITULO_PEQUENO)),
            retrato.lugar,
        );
    }
    let coluna = coluna
        .child(Texto::novo(retrato.titulo.clone(), texto::TITULO_PEQUENO).cortado())
        .child(Propriedade::nova(
            "itens",
            "Itens",
            escrever_numero(retrato.lista.quantos()),
        ));
    match (retrato.lugar, contagens) {
        (Lugar::Tudo, Some(contagens)) => coluna.child(Propriedade::nova(
            "peso",
            "Peso",
            escrever_bytes(contagens.bytes),
        )),
        _ => com_prazo(coluna, retrato.lugar),
    }
}

fn com_prazo(coluna: Div, lugar: Lugar) -> Div {
    match lugar {
        Lugar::Lixeira => coluna.child(
            div()
                .pt(px(espaco::E8))
                .child(Texto::novo(PRAZO, texto::ROTULO_PEQUENO)),
        ),
        _ => coluna,
    }
}
