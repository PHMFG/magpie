mod barra;
mod chegada;
mod colar;
mod de_fora;
mod ferramentas;
mod gravacao;
mod inspetor;
mod leitura;
mod levados;
mod lixeira;
mod menu;
mod pastas;
mod pergunta;
mod primeira_vez;

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Styled, Task, Window, div, prelude::FluentBuilder,
};
use rookery::store::{Erro, Ordem, PastaId};
use rookery::ui::{
    Aviso, Avisos, Botao, Coluna, ComTema, Dialogo, EventoDoMosaico, Icone, Legenda, Menu, Moldura,
    Mosaico, PorCima, Quebra, Vazio, acoes, trocar_modo,
};

use self::chegada::{Arraste, Chegada, Ritmo};
use self::de_fora::Relato;
use crate::endereco::Endereco;
use crate::janela::{
    AdicionarAPasta, CONTEXTO_DOS_ITENS, EscolherPasta, Importar, MoverParaLixeira, NovaPasta,
    VerDeFora, modo_do_sistema,
};
use crate::lista::Nenhuma;
use crate::lugar::Lugar;
use crate::nomes::Nomes;
use crate::retrato::{Contagens, Retrato};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vigilia {
    Ligada,
    Desligada,
}

enum Situacao {
    Abrindo,
    PrimeiraVez,
    Aberta(Box<Retrato>),
    Parada(Erro),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AvisoNaTela {
    Andamento,
    Outro,
}

pub struct Tela {
    endereco: Arc<Endereco>,
    pasta: Option<Arc<Path>>,
    vigilia: Vigilia,
    situacao: Situacao,
    contagens: Option<Contagens>,
    lugar: Lugar,
    nomes: Arc<Nomes>,
    foco: FocusHandle,
    entrada_da_barra: FocusHandle,
    antes_da_barra: Option<FocusHandle>,
    mosaico: Entity<Mosaico>,
    avisos: Entity<Avisos>,
    aviso: AvisoNaTela,
    importacao: Task<()>,
    ritmo: Ritmo,
    esperando_a_biblioteca: Vec<Chegada>,
    arraste: Arraste,
    gravacao: Task<()>,
    saindo: HashSet<Ordem>,
    pergunta: Option<Entity<Dialogo>>,
    pasta_da_pergunta: Option<PastaId>,
    ultimo_relato: Option<Rc<Relato>>,
    relatos_na_fila: VecDeque<Rc<Relato>>,
    menu: Entity<Menu>,
    menu_da_pasta: Entity<Menu>,
    leitura: Task<()>,
    contagem: Task<()>,
    espera: Task<()>,
    barra: Coluna,
    por_cima: PorCima,
}

impl Tela {
    pub fn nova(
        endereco: Endereco,
        vigilia: Vigilia,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mosaico = cx.new(|cx| {
            let mut mosaico = Mosaico::novo(Arc::new(Nenhuma), cx);
            mosaico.mostrar_legendas(Legenda::Visivel, cx);
            mosaico.trocar_coluna(ferramentas::COLUNA_INICIAL, cx);
            mosaico.esperar("Abrindo a biblioteca", cx);
            mosaico
        });
        cx.subscribe_in(
            &mosaico,
            janela,
            |tela, _, evento, janela, cx| match evento {
                EventoDoMosaico::MudouSelecao => cx.notify(),
                EventoDoMosaico::PediuMenu(ponto) => tela.abrir_menu(*ponto, janela, cx),
                EventoDoMosaico::Abriu(_) | EventoDoMosaico::PediuPrevia(_) => {}
            },
        )
        .detach();
        cx.observe_window_appearance(janela, |_, janela, cx| {
            let modo = modo_do_sistema(janela.appearance());
            if cx.tema().modo != modo {
                trocar_modo(cx, modo);
            }
        })
        .detach();
        let foco_das_fotos = mosaico.focus_handle(cx);
        cx.on_focus_in(&foco_das_fotos, janela, |_, janela, cx| {
            cx.defer_in(janela, |tela, _, cx| tela.mostrar_as_fotos(cx));
        })
        .detach();
        let entrada_da_barra = cx.focus_handle();
        cx.on_focus(&entrada_da_barra, janela, |_, janela, cx| {
            cx.defer_in(janela, |_, janela, cx| janela.focus_next(cx));
        })
        .detach();
        let foco = cx.focus_handle();
        foco.focus(janela, cx);
        cx.on_focus_lost(janela, |tela, janela, cx| tela.foco.focus(janela, cx))
            .detach();
        let mut tela = Self {
            endereco: Arc::new(endereco),
            pasta: None,
            vigilia,
            situacao: Situacao::Abrindo,
            contagens: None,
            lugar: Lugar::Tudo,
            nomes: Arc::default(),
            foco,
            entrada_da_barra,
            antes_da_barra: None,
            mosaico,
            avisos: cx.new(Avisos::novos),
            aviso: AvisoNaTela::Outro,
            importacao: Task::ready(()),
            ritmo: Ritmo::Parado,
            esperando_a_biblioteca: Vec::new(),
            arraste: Arraste::Nenhum,
            gravacao: Task::ready(()),
            saindo: HashSet::new(),
            pergunta: None,
            pasta_da_pergunta: None,
            ultimo_relato: None,
            relatos_na_fila: VecDeque::new(),
            menu: cx.new(|cx| Menu::novo("Ações do item", [], cx)),
            menu_da_pasta: cx.new(|cx| Menu::novo("Ações da pasta", [], cx)),
            leitura: Task::ready(()),
            contagem: Task::ready(()),
            espera: Task::ready(()),
            barra: Coluna::Aberta,
            por_cima: PorCima::Nada,
        };
        tela.abrir_com(janela, cx, Endereco::abrir);
        tela
    }

    fn trocar_situacao(&mut self, nova: Situacao, cx: &mut Context<Self>) {
        self.situacao = nova;
        cx.notify();
    }

    fn avisar(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>) {
        self.aviso = AvisoNaTela::Outro;
        self.avisos
            .update(cx, |avisos, cx| avisos.mostrar(aviso, janela, cx));
    }

    fn outro_aviso_aberto(&self, cx: &App) -> bool {
        self.aviso == AvisoNaTela::Outro && self.avisos.read(cx).aberto()
    }

    fn avisar_andamento(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>) {
        if self.outro_aviso_aberto(cx) {
            return;
        }
        self.aviso = AvisoNaTela::Andamento;
        self.avisos
            .update(cx, |avisos, cx| avisos.mostrar(aviso, janela, cx));
    }

    fn ir_para(&mut self, lugar: Lugar, janela: &mut Window, cx: &mut Context<Self>) {
        self.por_cima = PorCima::Nada;
        self.lugar = lugar;
        self.ler_o_lugar(janela, cx);
        cx.notify();
    }

    fn alternar_barra(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        match Quebra::da_largura(janela.viewport_size().width) {
            Quebra::Larga | Quebra::Media => self.barra = self.barra.outra(),
            Quebra::Estreita | Quebra::Compacta if self.por_cima == PorCima::Barra => {
                self.recolher(janela, cx);
            }
            Quebra::Estreita | Quebra::Compacta => self.abrir_a_barra_por_cima(janela, cx),
        }
        cx.notify();
    }

    fn abrir_a_barra_por_cima(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.por_cima = PorCima::Barra;
        self.antes_da_barra = janela.focused(cx);
        self.entrada_da_barra.focus(janela, cx);
    }

    fn recolher(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.algo_por_cima_das_fotos(janela)
            && let Some(antes) = self.antes_da_barra.take()
        {
            antes.focus(janela, cx);
        }
        self.mostrar_as_fotos(cx);
    }

    fn conteudo(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.situacao {
            Situacao::Parada(erro) => {
                Vazio::novo(Icone::Aviso, erro.o_que_houve(), erro.proximo_passo())
                    .acao(Botao::novo("procurar", "Procurar a biblioteca").ao_clicar(
                        cx.listener(|tela, _, janela, cx| tela.procurar_biblioteca(janela, cx)),
                    ))
                    .into_any_element()
            }
            Situacao::Aberta(retrato) if retrato.lista.quantos() == 0 => match retrato.lugar {
                Lugar::Lixeira => lixeira::vazia().into_any_element(),
                _ => self
                    .area_de_soltar(cx)
                    .child(chegada::convite(cx))
                    .into_any_element(),
            },
            _ if self.arraste != Arraste::Nenhum => self.mosaico_com_arquivos_em_cima(cx),
            _ => self.itens().into_any_element(),
        }
    }

    fn itens(&self) -> Div {
        div()
            .size_full()
            .key_context(CONTEXTO_DOS_ITENS)
            .child(self.mosaico.clone())
    }

    fn moldura(&self, janela: &Window, cx: &mut Context<Self>) -> Moldura {
        let tela = cx.weak_entity();
        let moldura = Moldura::nova(barra::placa(cx), self.conteudo(cx))
            .coluna_lateral(self.barra)
            .por_cima(self.por_cima)
            .ao_recolher(move |janela, cx| {
                let _a_tela_fechou = tela.update(cx, |tela, cx| tela.recolher(janela, cx));
            });
        let Situacao::Aberta(retrato) = &self.situacao else {
            return moldura;
        };
        let mosaico = self.mosaico.read(cx);
        let (escolhidos, coluna, vista) = (
            mosaico.selecao().quantos(),
            mosaico.coluna(),
            mosaico.vista(),
        );
        let ferramentas = [
            ferramentas::tamanho(coluna, cx).into_any_element(),
            ferramentas::vista(vista, cx).into_any_element(),
        ];
        let contagens = self.contagens.as_ref();
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        let mut moldura = barra::preencher(moldura, retrato, contagens, &self.entrada_da_barra, cx)
            .inspetor(inspetor::resumo(retrato, contagens, escolhidos));
        if self.barra_escondida(quebra) {
            moldura = moldura.ferramenta(ferramentas::abrir_barra(cx));
        }
        moldura = moldura.ferramenta(ferramentas::titulo(retrato, cx));
        if let Lugar::Pasta(pasta) = retrato.lugar {
            moldura = moldura.ferramenta(pastas::botao_da_pasta(pasta, cx));
        }
        if quebra != Quebra::Compacta {
            moldura = ferramentas.into_iter().fold(moldura, Moldura::ferramenta);
        }
        if retrato.lugar == Lugar::Lixeira {
            return moldura.ferramenta(lixeira::botao_de_trazer(escolhidos, cx));
        }
        let moldura = moldura.ferramenta(lixeira::botao_de_mover(escolhidos, cx));
        match quebra {
            Quebra::Compacta => moldura.ferramenta(chegada::icone_de_importar(cx)),
            _ => moldura.ferramenta(chegada::botao_de_importar(cx)),
        }
    }

    fn algo_por_cima_das_fotos(&self, janela: &Window) -> bool {
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        match self.por_cima {
            PorCima::Nada => false,
            PorCima::Barra => quebra < Quebra::Media,
            PorCima::Inspetor => quebra < Quebra::Larga,
        }
    }

    fn mostrar_as_fotos(&mut self, cx: &mut Context<Self>) {
        self.por_cima = PorCima::Nada;
        cx.notify();
    }

    fn com_atalhos(
        &self,
        conteudo: AnyElement,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .track_focus(&self.foco)
            .on_action(cx.listener(|tela, _: &Importar, janela, cx| {
                tela.escolher_arquivos(janela, cx);
            }))
            .on_action(cx.listener(|tela, _: &NovaPasta, janela, cx| tela.criar_pasta(janela, cx)))
            .when(self.ultimo_relato.is_some(), |tela| {
                tela.on_action(cx.listener(|tela, _: &VerDeFora, janela, cx| {
                    tela.ver_o_ultimo_relato(janela, cx);
                }))
            })
            .when(!self.algo_por_cima_das_fotos(janela), |tela| {
                Self::com_atalhos_das_fotos(tela, cx)
            })
            .child(conteudo)
            .child(self.avisos.clone())
    }

    fn com_atalhos_das_fotos(tela: Div, cx: &mut Context<Self>) -> Div {
        tela.on_action(cx.listener(|tela, _: &acoes::Colar, janela, cx| tela.colar(janela, cx)))
            .on_action(cx.listener(|tela, _: &MoverParaLixeira, janela, cx| {
                tela.mover_escolhidos(janela, cx);
            }))
            .on_action(cx.listener(|tela, _: &AdicionarAPasta, janela, cx| {
                tela.escolher_pasta(janela, cx);
            }))
            .on_action(cx.listener(|tela, _: &EscolherPasta, janela, cx| {
                tela.escolher_pasta(janela, cx);
            }))
    }

    fn barra_escondida(&self, quebra: Quebra) -> bool {
        match quebra {
            Quebra::Larga | Quebra::Media => self.barra == Coluna::Recolhida,
            Quebra::Estreita => true,
            Quebra::Compacta => false,
        }
    }
}

impl Render for Tela {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.conferir_arraste(cx);
        let conteudo = match self.situacao {
            Situacao::PrimeiraVez => primeira_vez::desenhar(janela, cx).into_any_element(),
            _ => self.moldura(janela, cx).into_any_element(),
        };
        Self::perceber_arquivos(div(), cx)
            .relative()
            .size_full()
            .child(self.com_atalhos(conteudo, janela, cx))
            .child(self.menu.clone())
            .child(self.menu_da_pasta.clone())
            .children(self.pergunta.clone())
    }
}
