use std::path::PathBuf;

use gpui::{Context, IntoElement, ParentElement, Styled, div, px};
use rookery::cli::{escrever_bytes, escrever_numero};
use rookery::tokens::{espaco, texto};
use rookery::ui::{
    BotaoDeIcone, ComTema, Estado, Icone, ItemDeNavegacao, ItensArrastados, Moldura, Onde, Placa,
    Texto, TituloDeGrupo,
};

use super::Tela;
use crate::endereco::APP;
use crate::lugar::Lugar;
use crate::retrato::{Contagens, Retrato};

pub fn placa(cx: &mut Context<Tela>) -> Placa {
    Placa::nova(APP).acao(
        BotaoDeIcone::novo("barra", Icone::Barra, "Esconder a barra")
            .onde(Onde::Placa)
            .ao_clicar(cx.listener(|tela, _, janela, cx| tela.alternar_barra(janela, cx))),
    )
}

const LUGARES: [(Lugar, Icone, &str); 5] = [
    (Lugar::Tudo, Icone::Biblioteca, "Tudo"),
    (Lugar::Entrada, Icone::Entrada, "Entrada"),
    (Lugar::Recentes, Icone::Recente, "Recentes"),
    (Lugar::SemEtiqueta, Icone::Etiqueta, "Sem etiqueta"),
    (Lugar::Lixeira, Icone::Lixeira, "Lixeira"),
];

pub fn preencher(
    moldura: Moldura,
    retrato: &Retrato,
    contagens: Option<&Contagens>,
    cx: &mut Context<Tela>,
) -> Moldura {
    let ligar = |item: ItemDeNavegacao, lugar: Lugar| {
        let item = item
            .estado(Estado::from(lugar == retrato.lugar))
            .ao_clicar(cx.listener(move |tela, _, janela, cx| tela.ir_para(lugar, janela, cx)));
        let item = match lugar {
            Lugar::Lixeira => item
                .ao_receber(
                    cx.listener(|tela, arrastados: &ItensArrastados, janela, cx| {
                        tela.mover_arrastados(&arrastados.0, janela, cx);
                    }),
                )
                .ao_soltar(cx.listener(|tela, _: &[PathBuf], janela, cx| {
                    tela.recusar_na_lixeira(janela, cx);
                })),
            _ => item.ao_soltar(cx.listener(move |tela, soltos: &[PathBuf], janela, cx| {
                tela.trazer(soltos.to_vec(), lugar.destino(), janela, cx);
            })),
        };
        match contagens.and_then(|contagens| contagens.do_lugar(lugar)) {
            Some(itens) => item.contagem(escrever_numero(itens)),
            None => item,
        }
    };
    let mut moldura = LUGARES
        .into_iter()
        .fold(moldura, |moldura, (lugar, icone, nome)| {
            moldura.na_barra(ligar(ItemDeNavegacao::novo(nome, icone, nome), lugar))
        });
    if !retrato.pastas.is_empty() {
        moldura = moldura.na_barra(titulo_das_pastas());
    }
    for pasta in &retrato.pastas {
        let item = ItemDeNavegacao::novo(pasta.id.to_string(), Icone::Pasta, pasta.nome.clone())
            .nivel(pasta.nivel);
        moldura = moldura.na_barra(ligar(item, Lugar::Pasta(pasta.id)));
    }
    let moldura = moldura.na_barra(div().flex_1());
    match contagens {
        Some(contagens) => moldura.na_barra(rodape(contagens.bytes, cx)),
        None => moldura,
    }
}

fn titulo_das_pastas() -> impl IntoElement {
    div()
        .pt(px(espaco::E8))
        .child(TituloDeGrupo::novo("Pastas").onde(Onde::Chassi))
}

fn rodape(bytes: u64, cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let chassi = cx.tema().chassi;
    div()
        .flex()
        .flex_col()
        .px(px(espaco::E8))
        .child(Texto::novo("Tudo neste Mac", texto::ROTULO_MEDIO).cor(chassi.texto))
        .child(Texto::novo(escrever_bytes(bytes), texto::ROTULO_PEQUENO).cor(chassi.texto_medio))
}
