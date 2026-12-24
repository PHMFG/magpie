use std::io::ErrorKind;
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use gpui::{
    App, AppContext, ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, StatefulInteractiveElement, Styled,
    UniformListScrollHandle, Window, div, point, prelude::FluentBuilder, px, uniform_list,
};
use rookery::cli::{contar, escrever_numero};
use rookery::store::Erro;
use rookery::tokens::{altura, espaco, raio, texto, traco};
use rookery::ui::{Aviso, BarraDeRolagem, ComTema, Dialogo, Resposta, Texto, tinta};

use super::Tela;
use crate::importar::{DeFora, Importacao, Motivo};

const PERGUNTA: &str = "Copiar a lista do que ficou de fora?";
const COPIAR: &str = "Copiar a lista";
const VER: &str = "Ver quais";
const ALTURA_DA_LINHA: f32 = altura::CONTROLE_GRANDE + espaco::E8;
const LINHAS_A_VISTA: u8 = 6;

pub enum Fim {
    Completo,
    Cancelado,
    Impedido(Erro),
}

pub struct Relato {
    de_fora: Vec<DeFora>,
    fim: Fim,
}

impl Relato {
    pub const fn novo(de_fora: Vec<DeFora>, fim: Fim) -> Self {
        Self { de_fora, fim }
    }

    fn frase(&self) -> String {
        let quantos = contar(self.de_fora.len(), "ficou de fora", "ficaram de fora");
        let motivo = match &self.fim {
            Fim::Impedido(erro) => format!(": {erro}"),
            Fim::Completo | Fim::Cancelado => String::new(),
        };
        format!("{quantos}{motivo}. O Magpie não mexeu nos originais.")
    }

    fn escrito(&self) -> String {
        let linhas: Vec<String> = self
            .de_fora
            .iter()
            .map(|de_fora| {
                let motivo = dizer_motivo(de_fora, &self.fim);
                format!("{}\t{motivo}", de_fora.caminho.display())
            })
            .collect();
        linhas.join("\n")
    }
}

struct ListaDeFora {
    relato: Rc<Relato>,
    foco: FocusHandle,
    rolagem: UniformListScrollHandle,
}

impl ListaDeFora {
    fn linhas(&self, faixa: Range<usize>, cx: &App) -> Vec<impl IntoElement + use<>> {
        self.relato.de_fora[faixa.clone()]
            .iter()
            .zip(faixa)
            .map(|(de_fora, indice)| linha(indice, de_fora, &self.relato.fim, cx))
            .collect()
    }

    fn teclar(&mut self, evento: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let alca = self.rolagem.0.borrow().base_handle.clone();
        let (atual, fim) = (alca.offset().y, -alca.max_offset().y);
        let linha = px(ALTURA_DA_LINHA);
        let pagina = linha * f32::from(LINHAS_A_VISTA);
        let nova = match evento.keystroke.key.as_str() {
            "down" => atual - linha,
            "up" => atual + linha,
            "pagedown" => atual - pagina,
            "pageup" => atual + pagina,
            "home" => px(0.0),
            "end" => fim,
            _ => return,
        };
        alca.set_offset(point(px(0.0), nova.clamp(fim, px(0.0))));
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for ListaDeFora {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quantos = self.relato.de_fora.len();
        let a_vista = quantos.min(LINHAS_A_VISTA.into());
        let a_vista = u8::try_from(a_vista).unwrap_or(LINHAS_A_VISTA);
        let alca = self.rolagem.0.borrow().base_handle.clone();
        let anel = tinta(cx.tema().borda.forte);
        let linhas = uniform_list(
            "linhas",
            quantos,
            cx.processor(|lista, faixa, _, cx| lista.linhas(faixa, cx)),
        );
        let com_anel = self.foco.is_focused(janela) && janela.last_input_was_keyboard();
        div()
            .id("de-fora")
            .role(Role::List)
            .aria_label("O que ficou de fora")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::teclar))
            .relative()
            .h(px(f32::from(a_vista) * ALTURA_DA_LINHA))
            .child(linhas.track_scroll(&self.rolagem).size_full())
            .child(BarraDeRolagem::da_alca("rolagem", &alca))
            .when(com_anel, |lista| {
                lista.child(
                    div()
                        .absolute()
                        .inset(px(-espaco::E8))
                        .rounded(px(raio::CONTROLE))
                        .border(px(traco::MARCA))
                        .border_color(anel),
                )
            })
    }
}

impl Tela {
    pub(super) fn encerrar(
        &mut self,
        importacao: Importacao,
        fim: Fim,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let onde = self.dizer_onde_ficou(&importacao);
        let aviso = resumo(&importacao, &fim, onde.as_deref());
        let so_cancelou = matches!(fim, Fim::Cancelado) && importacao.falhas().is_empty();
        let de_fora = importacao.de_fora();
        if de_fora.is_empty() {
            self.avisar(aviso, janela, cx);
            return;
        }
        let relato = Rc::new(Relato::novo(de_fora, fim));
        if so_cancelou {
            self.ultimo_relato = Some(relato);
            self.oferecer_a_lista(aviso, janela, cx);
        } else {
            self.avisar(aviso, janela, cx);
            self.mostrar_relato(relato, janela, cx);
        }
    }

    pub(super) fn mostrar_relato(
        &mut self,
        relato: Rc<Relato>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ultimo_relato = Some(Rc::clone(&relato));
        self.relatos_na_fila.push_back(relato);
        self.mostrar_a_lista_da_vez(janela, cx);
    }

    pub(super) fn ver_o_ultimo_relato(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(relato) = self.ultimo_relato.clone() {
            self.mostrar_relato(relato, janela, cx);
        }
    }

    pub(super) fn mostrar_a_lista_da_vez(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.perguntando(cx) {
            return;
        }
        let Some(relato) = self.relatos_na_fila.pop_front() else {
            return;
        };
        let foco = cx.focus_handle().tab_stop(true);
        let lista = cx.new(|_| ListaDeFora {
            relato: Rc::clone(&relato),
            foco: foco.clone(),
            rolagem: UniformListScrollHandle::new(),
        });
        let frase = relato.frase();
        self.abrir_dialogo(
            |cx| Dialogo::novo(PERGUNTA, frase, COPIAR, cx).conteudo(lista, Some(foco)),
            move |tela, resposta, janela, cx| match resposta {
                Resposta::Confirmou => {
                    cx.write_to_clipboard(ClipboardItem::new_string(relato.escrito()));
                    tela.avisar(Aviso::novo("Lista copiada."), janela, cx);
                }
                Resposta::Cancelou => {
                    let aviso = Aviso::novo("A lista continua no menu Arquivo.");
                    tela.oferecer_a_lista(aviso, janela, cx);
                }
            },
            janela,
            cx,
        );
    }

    fn oferecer_a_lista(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>) {
        let tela = cx.weak_entity();
        let aviso = aviso.oferecer(VER, move |janela, cx| {
            let _a_tela_fechou = tela.update(cx, |tela, cx| tela.ver_o_ultimo_relato(janela, cx));
        });
        self.avisar(aviso, janela, cx);
    }
}

fn linha(indice: usize, de_fora: &DeFora, fim: &Fim, cx: &App) -> impl IntoElement + use<> {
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
            Texto::novo(dizer_motivo(de_fora, fim), texto::ROTULO_PEQUENO)
                .id("motivo")
                .cor(cores.medio)
                .cortado(),
        )
}

fn resumo(importacao: &Importacao, fim: &Fim, onde: Option<&str>) -> Aviso {
    let guardados = contar(
        importacao.guardados(),
        "arquivo guardado",
        "arquivos guardados",
    );
    let guardados = match onde {
        Some(onde) => format!("{guardados} {onde}"),
        None => guardados,
    };
    let de_fora = escrever_numero(importacao.quantos_de_fora());
    match (fim, importacao.falhas()) {
        (Fim::Impedido(erro), _) => Aviso::erro(format!(
            "{guardados} antes de parar, {de_fora} de fora: {erro}"
        )),
        (Fim::Cancelado, _) => Aviso::novo(format!("Cancelado. {guardados}, {de_fora} de fora.")),
        (Fim::Completo, []) if importacao.total() == 0 => {
            Aviso::novo("Não havia arquivos para guardar.")
        }
        (Fim::Completo, []) => Aviso::novo(format!("{guardados}.")),
        (Fim::Completo, [falha]) => Aviso::erro(format!(
            "{guardados}. {} ficou de fora: {}",
            nome_do(&falha.caminho),
            dizer_motivo(falha, fim)
        )),
        (Fim::Completo, _) => Aviso::erro(format!("{guardados}, {de_fora} de fora.")),
    }
}

fn nome_do(caminho: &Path) -> String {
    caminho
        .file_name()
        .unwrap_or(caminho.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn dizer_motivo(de_fora: &DeFora, fim: &Fim) -> String {
    match (&de_fora.motivo, fim) {
        (Motivo::SemVez, Fim::Impedido(erro)) => format!("Não entrou: {}.", erro.o_que_houve()),
        (Motivo::SemVez, Fim::Cancelado) => "Não entrou: a importação foi cancelada.".to_owned(),
        (Motivo::SemVez, Fim::Completo) => "Não entrou: a importação parou antes.".to_owned(),
        (Motivo::PastaFechada, _) => "Não deu para abrir a pasta. Nada dela entrou.".to_owned(),
        (Motivo::Falhou(Erro::Arquivo { caminho, causa }), _) if *caminho == de_fora.caminho => {
            match causa.kind() {
                ErrorKind::NotFound => "Não está mais nesse lugar.".to_owned(),
                ErrorKind::PermissionDenied => "Sem permissão para ler.".to_owned(),
                _ => format!("Não deu para ler: {causa}."),
            }
        }
        (Motivo::Falhou(erro), _) => format!("Não deu para guardar: {}.", erro.o_que_houve()),
    }
}
