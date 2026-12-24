use gpui::{Context, IntoElement, Window};
use rookery::cli::contar;
use rookery::ui::{Aviso, Botao, BotaoDeIcone, Destaque, Dialogo, Icone, Vazio};

use super::Tela;
use super::levados::Levados;
use super::menu::ligado;
use crate::lixeira::{Ida, Uso, mover_se_ninguem_usa, trazer_os_que_sobraram};
use crate::lugar::Lugar;

pub const MOVER: &str = "Mover para a lixeira";
pub const TRAZER: &str = "Trazer de volta";
const SEM_ESCOLHA: &str = "Escolha um item antes.";

impl Tela {
    pub(super) fn mover_escolhidos(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let ordens = self.escolhidos(cx);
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

    pub(super) fn recusar_na_lixeira(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let aviso = Aviso::novo("A lixeira só recebe itens da biblioteca.");
        self.avisar(aviso, janela, cx);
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
        self.perguntar(
            |cx| Dialogo::novo(pergunta, frase, MOVER, cx),
            move |tela, janela, cx| tela.mover_mesmo_em_uso(levados.clone(), janela, cx),
            janela,
            cx,
        );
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
        let itens = levados.itens;
        let voltar = ligado(cx, move |tela, janela, cx| {
            let itens = itens.clone();
            tela.gravar(
                janela,
                cx,
                move |biblioteca| trazer_os_que_sobraram(biblioteca, &itens),
                |_, (), _, _| {},
            );
        });
        self.avisar(Aviso::novo(frase).oferecer("Desfazer", voltar), janela, cx);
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
