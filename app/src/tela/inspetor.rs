use gpui::{IntoElement, ParentElement, Styled, div, px};
use rookery::cli::{contar, escrever_bytes, escrever_numero};
use rookery::tokens::{espaco, texto};
use rookery::ui::{Propriedade, Texto};

use crate::lugar::Lugar;
use crate::retrato::{Contagens, Retrato};

pub fn resumo(
    retrato: &Retrato,
    contagens: Option<&Contagens>,
    escolhidos: usize,
) -> impl IntoElement + use<> {
    let coluna = div().flex().flex_col().gap(px(espaco::E2));
    if escolhidos > 0 {
        let frase = contar(escolhidos, "item escolhido", "itens escolhidos");
        return coluna.child(Texto::novo(frase, texto::TITULO_PEQUENO));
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
        _ => coluna,
    }
}
