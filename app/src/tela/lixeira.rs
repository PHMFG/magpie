use std::collections::HashSet;
use std::sync::Arc;

use gpui::{AppContext, Context, IntoElement, Pixels, Point, Window};
use rookery::cli::contar;
use rookery::store::{Biblioteca, Erro, ItemId, Ordem};
use rookery::ui::{
    Aviso, Botao, BotaoDeIcone, Destaque, Dialogo, Entrada, Icone, ItemDeMenu, Natureza, Resposta,
    Selecao, Vazio,
};

use super::{Situacao, Tela};
use crate::lixeira::{Ida, Uso, mover_se_ninguem_usa};
use crate::lugar::Lugar;

const MOVER: &str = "Mover para a lixeira";
const TRAZER: &str = "Trazer de volta";
const SEM_ESCOLHA: &str = "Escolha um item antes.";

#[derive(Clone)]
struct Levados {
    ordens: HashSet<Ordem>,
    itens: Arc<[ItemId]>,
}

impl Levados {
    fn achar(biblioteca: &Biblioteca, ordens: HashSet<Ordem>) -> Result<Self, Erro> {
        let leitor = biblioteca.leitor()?;
        let itens = ordens
            .iter()
            .map(|ordem| leitor.identificador(*ordem))
            .collect::<Result<_, Erro>>()?;
        Ok(Self { ordens, itens })
    }

    fn contados(&self) -> String {
        contar(self.itens.len(), "item", "itens")
    }
}

impl Tela {
    fn escolhidos(&self, cx: &Context<Self>) -> HashSet<Ordem> {
        self.ordens_de(self.mosaico.read(cx).selecao())
    }

    fn ordens_de(&self, selecao: &Selecao) -> HashSet<Ordem> {
        match &self.situacao {
            Situacao::Aberta(retrato) => retrato.lista.escolhidos(selecao),
            _ => HashSet::new(),
        }
    }

    pub(super) fn mover_escolhidos(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.mover_para_lixeira(self.escolhidos(cx), janela, cx);
    }

    pub(super) fn mover_arrastados(
        &mut self,
        selecao: &Selecao,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mover_para_lixeira(self.ordens_de(selecao), janela, cx);
    }

    pub(super) fn recusar_na_lixeira(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let aviso = Aviso::novo("A lixeira só recebe itens da biblioteca.");
        self.avisar(aviso, janela, cx);
    }

    fn mover_para_lixeira(
        &mut self,
        ordens: HashSet<Ordem>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ordens.is_empty() || self.lugar == Lugar::Lixeira {
            return;
        }
        self.gravar(
            janela,
            cx,
            move |biblioteca| {
                let levados = Levados::achar(biblioteca, ordens)?;
                let ida = mover_se_ninguem_usa(biblioteca, &levados.itens)?;
                Ok((levados, ida))
            },
            |tela, (levados, ida), janela, cx| match ida {
                Ida::Feita => tela.oferecer_volta(levados, janela, cx),
                Ida::EmUso(uso) => tela.avisar_do_uso(levados, uso, janela, cx),
            },
        );
    }

    fn avisar_do_uso(
        &mut self,
        levados: Levados,
        uso: Uso,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pergunta = format!("Mover {} para a lixeira?", levados.contados());
        let frase = dizer_uso(levados.itens.len(), uso);
        let dialogo = cx.new(|cx| Dialogo::novo(pergunta, frase, MOVER, cx));
        cx.subscribe_in(&dialogo, janela, move |tela, _, resposta, janela, cx| {
            if *resposta == Resposta::Confirmou {
                tela.mover_mesmo_em_uso(levados.clone(), janela, cx);
            }
        })
        .detach();
        dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
        self.pergunta = Some(dialogo);
        cx.notify();
    }

    fn mover_mesmo_em_uso(
        &mut self,
        levados: Levados,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let itens = levados.itens.clone();
        self.gravar(
            janela,
            cx,
            move |biblioteca| biblioteca.mandar_para_lixeira(&itens),
            |tela, (), janela, cx| tela.oferecer_volta(levados, janela, cx),
        );
    }

    fn oferecer_volta(&mut self, levados: Levados, janela: &mut Window, cx: &mut Context<Self>) {
        let frase = format!("{} na lixeira.", levados.contados());
        self.saindo = levados.ordens;
        let (tela, itens) = (cx.weak_entity(), levados.itens);
        let aviso = Aviso::novo(frase).oferecer("Desfazer", move |janela, cx| {
            let itens = itens.clone();
            let _a_tela_fechou = tela.update(cx, |tela, cx| {
                tela.gravar(
                    janela,
                    cx,
                    move |biblioteca| biblioteca.trazer_da_lixeira(&itens),
                    |_, (), _, _| {},
                );
            });
        });
        self.avisar(aviso, janela, cx);
    }

    pub(super) fn trazer_escolhidos(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let ordens = self.escolhidos(cx);
        if ordens.is_empty() || self.lugar != Lugar::Lixeira {
            return;
        }
        self.gravar(
            janela,
            cx,
            move |biblioteca| {
                let levados = Levados::achar(biblioteca, ordens)?;
                biblioteca.trazer_da_lixeira(&levados.itens)?;
                Ok(levados)
            },
            |tela, levados, janela, cx| {
                let frase = format!("{} de volta.", levados.contados());
                tela.saindo = levados.ordens;
                tela.avisar(Aviso::novo(frase), janela, cx);
            },
        );
    }

    pub(super) fn abrir_menu(
        &mut self,
        ponto: Point<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tela = cx.weak_entity();
        let entrada: Entrada = if self.lugar == Lugar::Lixeira {
            ItemDeMenu::novo(TRAZER)
                .icone(Icone::Desfazer)
                .ao_escolher(move |janela, cx| {
                    let _a_tela_fechou =
                        tela.update(cx, |tela, cx| tela.trazer_escolhidos(janela, cx));
                })
        } else {
            ItemDeMenu::novo(MOVER)
                .icone(Icone::Lixeira)
                .atalho("⌫")
                .natureza(Natureza::Apagar)
                .ao_escolher(move |janela, cx| {
                    let _a_tela_fechou =
                        tela.update(cx, |tela, cx| tela.mover_escolhidos(janela, cx));
                })
        }
        .into();
        self.menu.update(cx, |menu, cx| {
            menu.trocar_entradas([entrada], cx);
            menu.abrir_em(ponto, janela, cx);
        });
    }
}

fn dizer_uso(levados: usize, uso: Uso) -> String {
    let paginas = contar(uso.paginas, "página", "páginas");
    let onde = match (levados, uso.itens) {
        (1, _) => format!("Ele aparece em {paginas}."),
        (_, 1) => format!("Um deles aparece em {paginas}."),
        (todos, usados) if todos == usados => format!("Eles aparecem em {paginas}."),
        (_, usados) => format!("{usados} deles aparecem em {paginas}."),
    };
    format!("{onde} A lixeira não tira nada das páginas.")
}

pub fn botao_de_mover(escolhidos: usize, cx: &mut Context<Tela>) -> BotaoDeIcone {
    let botao = BotaoDeIcone::novo("lixeira", Icone::Lixeira, MOVER).atalho("⌫");
    if escolhidos == 0 {
        botao.desativado(SEM_ESCOLHA)
    } else {
        botao.ao_clicar(cx.listener(|tela, _, janela, cx| tela.mover_escolhidos(janela, cx)))
    }
}

pub fn botao_de_trazer(escolhidos: usize, cx: &mut Context<Tela>) -> Botao {
    let botao = Botao::novo("trazer", TRAZER)
        .destaque(Destaque::Primario)
        .icone(Icone::Desfazer);
    if escolhidos == 0 {
        botao.desativado(SEM_ESCOLHA)
    } else {
        botao.ao_clicar(cx.listener(|tela, _, janela, cx| tela.trazer_escolhidos(janela, cx)))
    }
}

pub fn vazia() -> impl IntoElement {
    Vazio::novo(
        Icone::Lixeira,
        "Lixeira vazia",
        "O que você excluir fica aqui por 30 dias.",
    )
}
