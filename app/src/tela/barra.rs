use std::path::PathBuf;

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Styled, div, px,
};
use rookery::cli::{escrever_bytes, escrever_numero};
use rookery::tokens::{espaco, texto};
use rookery::ui::{
    BotaoDeIcone, ComTema, Estado, Icone, ItemDeNavegacao, ItensArrastados, Moldura, NivelDaBarra,
    Onde, Placa, Texto, TituloDeGrupo,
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
    entrada: &FocusHandle,
    cx: &mut Context<Tela>,
) -> Moldura {
    let titulo = titulo_das_pastas(cx);
    let ligar = |item: ItemDeNavegacao, lugar: Lugar| {
        let item = item
            .estado(Estado::from(lugar == retrato.lugar))
            .ao_clicar(cx.listener(move |tela, _, janela, cx| tela.ir_para(lugar, janela, cx)));
        let item = match lugar {
            Lugar::Lixeira => item
                .ao_receber(cx.listener(|tela, _: &ItensArrastados, janela, cx| {
                    tela.mover_escolhidos(janela, cx);
                }))
                .ao_soltar(cx.listener(|tela, _: &[PathBuf], janela, cx| {
                    tela.recusar_na_lixeira(janela, cx);
                })),
            _ => item.ao_soltar(cx.listener(move |tela, soltos: &[PathBuf], janela, cx| {
                tela.trazer(soltos.to_vec(), lugar.destino(), janela, cx);
            })),
        };
        let item = match lugar {
            Lugar::Pasta(pasta) => {
                item.ao_receber(cx.listener(move |tela, _: &ItensArrastados, janela, cx| {
                    tela.receber_na_pasta(pasta, janela, cx);
                }))
            }
            _ => item,
        };
        match contagens.and_then(|contagens| contagens.do_lugar(lugar)) {
            Some(itens) => item.contagem(escrever_numero(itens)),
            None => item,
        }
    };
    let moldura = moldura.na_barra(div().absolute().track_focus(entrada));
    let mut moldura = LUGARES
        .into_iter()
        .fold(moldura, |moldura, (lugar, icone, nome)| {
            moldura.na_barra(ligar(ItemDeNavegacao::novo(nome, icone, nome), lugar))
        });
    moldura = moldura.na_barra(titulo);
    for galho in retrato.pastas.galhos() {
        let pasta = galho.id;
        let nivel = match galho.fundura {
            0 => NivelDaBarra::Primeiro,
            _ => NivelDaBarra::Segundo,
        };
        let item =
            ItemDeNavegacao::novo(pasta.to_string(), Icone::Pasta, galho.nome.clone()).nivel(nivel);
        let abrir_menu = cx.listener(move |tela, clique: &MouseDownEvent, janela, cx| {
            tela.abrir_menu_da_pasta(pasta, clique.position, janela, cx);
        });
        moldura = moldura.na_barra(
            div()
                .flex_none()
                .on_mouse_down(MouseButton::Right, abrir_menu)
                .child(ligar(item, Lugar::Pasta(pasta))),
        );
    }
    let moldura = moldura.na_barra(div().flex_1());
    match contagens {
        Some(contagens) => moldura.na_barra(rodape(contagens.bytes, cx)),
        None => moldura,
    }
}

fn titulo_das_pastas(cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    let criar = BotaoDeIcone::novo("nova-pasta", Icone::Mais, "Nova pasta")
        .atalho("⇧⌘N")
        .onde(Onde::Chassi)
        .ao_clicar(cx.listener(|tela, _, janela, cx| tela.criar_pasta(janela, cx)));
    div()
        .flex()
        .items_center()
        .justify_between()
        .pt(px(espaco::E8))
        .child(TituloDeGrupo::novo("Pastas").onde(Onde::Chassi))
        .child(criar)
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
