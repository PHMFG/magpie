use std::io::ErrorKind;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext, ClipboardItem, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, Role, StatefulInteractiveElement, Styled, Task, UniformListScrollHandle,
    Window, div, px, uniform_list,
};
use rookery::cli::contar;
use rookery::store::Erro;
use rookery::tokens::{altura, espaco, texto};
use rookery::ui::{Aviso, BarraDeRolagem, ComTema, Dialogo, Resposta, Texto};

use super::Tela;
use crate::importar::{DeFora, Motivo};

const PERGUNTA: &str = "Copiar a lista do que ficou de fora?";
const COPIAR: &str = "Copiar a lista";
const ALTURA_DA_LINHA: f32 = altura::CONTROLE_GRANDE + espaco::E8;
const LINHAS_A_VISTA: u8 = 6;
const ESPERA_PELA_VEZ: Duration = Duration::from_millis(200);

pub struct ListaDeFora {
    de_fora: Rc<[DeFora]>,
    rolagem: UniformListScrollHandle,
}

impl ListaDeFora {
    fn linhas(&self, faixa: Range<usize>, cx: &App) -> Vec<impl IntoElement + use<>> {
        self.de_fora[faixa.clone()]
            .iter()
            .zip(faixa)
            .map(|(de_fora, indice)| linha(indice, de_fora, cx))
            .collect()
    }
}

impl Render for ListaDeFora {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quantos = self.de_fora.len();
        let a_vista = quantos.min(LINHAS_A_VISTA.into());
        let a_vista = u8::try_from(a_vista).unwrap_or(LINHAS_A_VISTA);
        let alca = self.rolagem.0.borrow().base_handle.clone();
        let linhas = uniform_list(
            "linhas",
            quantos,
            cx.processor(|lista, faixa, _, cx| lista.linhas(faixa, cx)),
        );
        div()
            .id("de-fora")
            .role(Role::List)
            .aria_label("O que ficou de fora")
            .relative()
            .h(px(f32::from(a_vista) * ALTURA_DA_LINHA))
            .child(linhas.track_scroll(&self.rolagem).size_full())
            .child(BarraDeRolagem::da_alca("rolagem", &alca))
    }
}

impl Tela {
    pub(super) fn mostrar_de_fora(
        &mut self,
        de_fora: Rc<[DeFora]>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anterior = std::mem::replace(&mut self.lista_a_mostrar, Task::ready(()));
        self.lista_a_mostrar = cx.spawn_in(janela, async move |tela, cx| {
            anterior.await;
            while tela.read_with(cx, Self::perguntando).unwrap_or(false) {
                cx.background_executor().timer(ESPERA_PELA_VEZ).await;
            }
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                tela.abrir_lista(de_fora, janela, cx);
            });
        });
    }

    fn perguntando(&self, cx: &App) -> bool {
        let aberto = |dialogo: &Entity<Dialogo>| dialogo.read(cx).aberto();
        self.pergunta.as_ref().is_some_and(aberto) || self.de_fora.as_ref().is_some_and(aberto)
    }

    fn abrir_lista(&mut self, de_fora: Rc<[DeFora]>, janela: &mut Window, cx: &mut Context<Self>) {
        let lista = cx.new(|_| ListaDeFora {
            de_fora: Rc::clone(&de_fora),
            rolagem: UniformListScrollHandle::new(),
        });
        let frase = format!(
            "{}. O Magpie não mexeu nos originais.",
            contar(de_fora.len(), "ficou de fora", "ficaram de fora")
        );
        let dialogo = cx.new(|cx| Dialogo::novo(PERGUNTA, frase, COPIAR, cx).conteudo(lista, None));
        cx.subscribe_in(&dialogo, janela, move |tela, _, resposta, janela, cx| {
            if *resposta == Resposta::Confirmou {
                cx.write_to_clipboard(ClipboardItem::new_string(escrever(&de_fora)));
                tela.avisar(Aviso::novo("Lista copiada."), janela, cx);
            }
            tela.de_fora = None;
            cx.notify();
        })
        .detach();
        dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
        self.de_fora = Some(dialogo);
        cx.notify();
    }
}

fn linha(indice: usize, de_fora: &DeFora, cx: &App) -> impl IntoElement + use<> {
    let cores = &cx.tema().texto;
    let pasta = de_fora.caminho.parent().map(nome_do).unwrap_or_default();
    let nome = nome_do(&de_fora.caminho);
    div()
        .id(indice)
        .role(Role::ListItem)
        .aria_label(nome.clone())
        .flex()
        .flex_col()
        .justify_center()
        .w_full()
        .h(px(ALTURA_DA_LINHA))
        .pr(px(espaco::E12))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(espaco::E8))
                .child(Texto::novo(nome, texto::CORPO_MEDIO).cortado_no_meio())
                .child(
                    Texto::novo(pasta, texto::ROTULO_PEQUENO)
                        .id("pasta")
                        .cor(cores.fraco)
                        .cortado(),
                ),
        )
        .child(
            Texto::novo(dizer_motivo(de_fora), texto::ROTULO_PEQUENO)
                .id("motivo")
                .cor(cores.medio)
                .cortado(),
        )
}

pub fn nome_do(caminho: &Path) -> String {
    caminho
        .file_name()
        .unwrap_or(caminho.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub fn dizer_motivo(de_fora: &DeFora) -> String {
    match &de_fora.motivo {
        Motivo::SemVez => "A importação parou antes dele.".to_owned(),
        Motivo::PastaFechada => "Não deu para abrir a pasta. Nada dela entrou.".to_owned(),
        Motivo::Falhou(Erro::Arquivo { caminho, causa }) if *caminho == de_fora.caminho => {
            match causa.kind() {
                ErrorKind::NotFound => "Não está mais nesse lugar.".to_owned(),
                ErrorKind::PermissionDenied => "Sem permissão para ler.".to_owned(),
                _ => format!("Não deu para ler: {causa}."),
            }
        }
        Motivo::Falhou(erro) => format!("Não deu para guardar: {}.", erro.o_que_houve()),
    }
}

fn escrever(de_fora: &[DeFora]) -> String {
    let linhas: Vec<String> = de_fora
        .iter()
        .map(|de_fora| format!("{}\t{}", de_fora.caminho.display(), dizer_motivo(de_fora)))
        .collect();
    linhas.join("\n")
}
