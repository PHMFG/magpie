use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, AsyncWindowContext, Context, DispatchPhase, DragMoveEvent,
    ExternalPaths, InteractiveElement, IntoElement, MouseUpEvent, ParentElement, PathPromptOptions,
    PlatformInput, Styled, Task, WeakEntity, Window, canvas, div,
};
use rookery::cli::escrever_numero;
use rookery::store::{Biblioteca, PastaId};
use rookery::ui::{AreaDeSoltar, Aviso, Botao, BotaoDeIcone, Destaque, Icone, Vazio};

use super::de_fora::{Fim, Relato};
use super::{Situacao, Tela};
use crate::colagem::ImagemColada;
use crate::endereco::autor;
use crate::importar::{DeFora, Importacao};
use crate::lugar::Lugar;

const ESPERA_PELO_AVISO: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ritmo {
    Parado,
    Andando,
    Parando,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arraste {
    Nenhum,
    Arquivos(Vec<PathBuf>),
}

impl Arraste {
    fn leva(&self, caminhos: &[PathBuf]) -> bool {
        matches!(self, Self::Arquivos(levados) if levados == caminhos)
    }
}

pub enum Chegada {
    Arquivos(Vec<PathBuf>),
    Imagem(ImagemColada),
}

impl Tela {
    pub(super) fn escolher_arquivos(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let destino = self.lugar.destino();
        let escolha = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some("Guardar".into()),
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let Ok(Ok(Some(origens))) = escolha.await else {
                return;
            };
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                tela.trazer(origens, destino, janela, cx);
            });
        })
        .detach();
    }

    pub(super) fn trazer(
        &mut self,
        origens: Vec<PathBuf>,
        destino: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.receber(Chegada::Arquivos(origens), destino, janela, cx);
    }

    pub(super) fn receber(
        &mut self,
        chegada: Chegada,
        destino: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.lugar == Lugar::Lixeira {
            self.ir_para(destino.map_or(Lugar::Entrada, Lugar::Pasta), janela, cx);
        }
        match (&self.pasta, &self.situacao) {
            (Some(pasta), _) => match chegada {
                Chegada::Arquivos(origens) => {
                    self.importar(pasta.clone(), origens, destino, janela, cx);
                }
                Chegada::Imagem(imagem) => self.guardar_colada(imagem, destino, janela, cx),
            },
            (None, Situacao::Parada(_)) => {
                let aviso = Aviso::erro("Abra a biblioteca antes de guardar arquivos.");
                self.avisar(aviso, janela, cx);
            }
            (None, Situacao::PrimeiraVez) => {
                self.esperando_a_biblioteca.push(chegada);
                self.criar_biblioteca(janela, cx);
            }
            (None, _) => self.esperando_a_biblioteca.push(chegada),
        }
    }

    pub(super) fn trazer_os_que_esperavam(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        for chegada in std::mem::take(&mut self.esperando_a_biblioteca) {
            self.receber(chegada, None, janela, cx);
        }
    }

    fn importar(
        &mut self,
        pasta: Arc<Path>,
        origens: Vec<PathBuf>,
        destino: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anterior = std::mem::replace(&mut self.importacao, Task::ready(()));
        self.importacao = cx.spawn_in(janela, async move |tela, cx| {
            anterior.await;
            let abrindo = cx.background_spawn(async move {
                Biblioteca::abrir(&*pasta, autor())
                    .and_then(|biblioteca| Importacao::nova(biblioteca, &origens, destino))
                    .map_err(|erro| (erro, origens))
            });
            let _a_janela_fechou = match abrindo.await {
                Ok(importacao) => acompanhar(&tela, importacao, cx).await,
                Err((erro, origens)) => tela.update_in(cx, |tela, janela, cx| {
                    tela.avisar(Aviso::erro(erro.to_string()), janela, cx);
                    let de_fora = origens.into_iter().map(DeFora::sem_vez).collect();
                    let relato = Relato::novo(de_fora, Fim::Impedido(erro));
                    tela.mostrar_relato(Rc::new(relato), janela, cx);
                }),
            };
        });
    }

    fn mostrar_andamento(
        &mut self,
        importacao: &Importacao,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Ritmo {
        let (feitos, total) = (importacao.feitos(), importacao.total());
        let frase = format!(
            "Guardando {} de {}",
            escrever_numero(feitos),
            escrever_numero(total)
        );
        let tela = cx.weak_entity();
        let aviso = Aviso::andamento(frase, fracao(feitos, total)).oferecer(
            "Cancelar",
            move |janela, cx| {
                let _a_tela_fechou = tela.update(cx, |tela, cx| tela.cancelar(janela, cx));
            },
        );
        if self.ritmo == Ritmo::Andando {
            self.avisar_andamento(aviso, janela, cx);
        }
        self.ritmo
    }

    fn cancelar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.ritmo = Ritmo::Parando;
        self.avisar_andamento(Aviso::novo("Parando de guardar."), janela, cx);
    }

    fn descansar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.ritmo = Ritmo::Parado;
        self.reler(janela, cx);
    }

    pub(super) fn ver_o_que_mudou(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let lendo_mais_abaixo = self.mosaico.read(cx).rolagem() > 0.0;
        if self.ritmo != Ritmo::Parado && lendo_mais_abaixo {
            self.contar(cx);
        } else {
            self.reler(janela, cx);
        }
    }

    pub(super) fn perceber_arquivos<E: InteractiveElement + ParentElement>(
        elemento: E,
        cx: &mut Context<Self>,
    ) -> E {
        elemento
            .on_drag_move::<ExternalPaths>(cx.listener(|tela, arraste, janela, cx| {
                contar_como_mouse(arraste, janela, cx);
                let caminhos = arraste.drag(cx).paths();
                if !tela.arraste.leva(caminhos) {
                    tela.arraste = Arraste::Arquivos(caminhos.to_vec());
                    cx.notify();
                }
            }))
            .child(Self::rede_de_soltar(cx))
    }

    fn rede_de_soltar(cx: &Context<Self>) -> impl IntoElement + use<> {
        let tela = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, (), janela, _| {
                janela.on_mouse_event(move |_: &MouseUpEvent, fase, janela, cx| {
                    if fase == DispatchPhase::Bubble {
                        let _a_tela_fechou =
                            tela.update(cx, |tela, cx| tela.trazer_o_que_sobrou(janela, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn trazer_o_que_sobrou(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let arraste = std::mem::replace(&mut self.arraste, Arraste::Nenhum);
        if let Arraste::Arquivos(caminhos) = arraste
            && cx.stop_active_drag(janela)
        {
            self.trazer(caminhos, self.lugar.destino(), janela, cx);
        }
    }

    pub(super) fn conferir_arraste(&mut self, cx: &Context<Self>) {
        if !cx.has_active_drag() {
            self.arraste = Arraste::Nenhum;
        }
    }

    pub(super) fn area_de_soltar(&self, cx: &mut Context<Self>) -> AreaDeSoltar {
        let destino = self.lugar.destino();
        AreaDeSoltar::nova("soltar", "Soltar arquivos").ao_soltar(cx.listener(
            move |tela, caminhos: &[PathBuf], janela, cx| {
                tela.trazer(caminhos.to_vec(), destino, janela, cx);
            },
        ))
    }

    pub(super) fn mosaico_com_arquivos_em_cima(&self, cx: &mut Context<Self>) -> AnyElement {
        let borda = div().absolute().inset_0().child(self.area_de_soltar(cx));
        div()
            .relative()
            .size_full()
            .child(self.mosaico.clone())
            .child(borda)
            .into_any_element()
    }
}

fn contar_como_mouse(arraste: &DragMoveEvent<ExternalPaths>, janela: &mut Window, cx: &mut App) {
    if janela.last_input_was_keyboard() {
        let movimento = arraste.event.clone();
        janela.defer(cx, |janela, cx| {
            janela.dispatch_event(PlatformInput::MouseMove(movimento), cx);
        });
    }
}

async fn acompanhar(
    tela: &WeakEntity<Tela>,
    mut importacao: Importacao,
    cx: &mut AsyncWindowContext,
) -> gpui::Result<()> {
    tela.update(cx, |tela, _| tela.ritmo = Ritmo::Andando)?;
    let mut fim = Fim::Completo;
    while importacao.falta() {
        let ritmo = tela.update_in(cx, |tela, janela, cx| {
            tela.mostrar_andamento(&importacao, janela, cx)
        })?;
        if ritmo == Ritmo::Parando {
            fim = Fim::Cancelado;
            break;
        }
        let andando = cx.background_spawn(async move {
            let passo = importacao.avancar();
            (importacao, passo)
        });
        let (de_volta, passo) = andando.await;
        importacao = de_volta;
        if let Err(erro) = passo {
            fim = Fim::Impedido(erro);
            break;
        }
    }
    tela.update_in(cx, Tela::descansar)?;
    while tela.read_with(cx, Tela::outro_aviso_aberto)? {
        cx.background_executor().timer(ESPERA_PELO_AVISO).await;
    }
    tela.update_in(cx, |tela, janela, cx| {
        tela.encerrar(importacao, fim, janela, cx);
    })
}

pub fn botao_de_importar(cx: &mut Context<Tela>) -> Botao {
    Botao::novo("importar", "Importar")
        .destaque(Destaque::Primario)
        .icone(Icone::Importar)
        .ao_clicar(cx.listener(|tela, _, janela, cx| tela.escolher_arquivos(janela, cx)))
}

pub fn icone_de_importar(cx: &mut Context<Tela>) -> BotaoDeIcone {
    BotaoDeIcone::novo("importar", Icone::Importar, "Importar")
        .atalho("⇧⌘I")
        .ao_clicar(cx.listener(|tela, _, janela, cx| tela.escolher_arquivos(janela, cx)))
}

pub fn convite(cx: &mut Context<Tela>) -> impl IntoElement + use<> {
    Vazio::novo(
        Icone::Importar,
        "Nada aqui ainda",
        "Solte arquivos ou pastas na janela.",
    )
    .acao(
        Botao::novo("escolher", "Escolher arquivos")
            .ao_clicar(cx.listener(|tela, _, janela, cx| tela.escolher_arquivos(janela, cx))),
    )
}

fn fracao(feitos: usize, total: usize) -> f32 {
    let em_mil = feitos.saturating_mul(1000) / total.max(1);
    f32::from(u16::try_from(em_mil).unwrap_or(1000)) / 1000.0
}
