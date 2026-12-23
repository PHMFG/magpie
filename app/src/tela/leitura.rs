use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext, Context, PathPromptOptions, Task, Window};
use rookery::store::{Biblioteca, Erro, Leitor};
use rookery::ui::Aviso;

use super::{Situacao, Tela, Vigilia};
use crate::endereco::{Endereco, autor};
use crate::retrato::{Contagens, Retrato};

const LIMITE_DA_ESPERA: Duration = Duration::from_secs(60);

impl Tela {
    pub(super) fn abrir_com(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
        abrir: impl FnOnce(&Endereco) -> Result<Option<PathBuf>, Erro> + Send + 'static,
    ) {
        self.fechar();
        let (endereco, lugar, nomes) = (self.endereco.clone(), self.lugar, self.nomes.clone());
        let abrindo = cx.background_spawn(async move {
            let Some(pasta) = abrir(&endereco)? else {
                return Ok(None);
            };
            let retrato = Retrato::ler(&pasta, lugar, nomes)?;
            Ok(Some((pasta, retrato)))
        });
        self.leitura = cx.spawn_in(janela, async move |tela, cx| {
            let aberta = abrindo.await;
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| match aberta {
                Ok(Some((pasta, retrato))) => {
                    tela.mostrar(retrato, janela, cx);
                    tela.comecar(pasta.into(), janela, cx);
                }
                Ok(None) => tela.trocar_situacao(Situacao::PrimeiraVez, cx),
                Err(erro) => tela.trocar_situacao(Situacao::Parada(erro), cx),
            });
        });
    }

    fn fechar(&mut self) {
        self.pasta = None;
        self.nomes = Arc::default();
        self.contagens = None;
        self.contagem = Task::ready(());
        self.espera = Task::ready(());
    }

    fn comecar(&mut self, pasta: Arc<Path>, janela: &mut Window, cx: &mut Context<Self>) {
        self.pasta = Some(pasta.clone());
        self.contar(cx);
        self.copiar_o_dia(pasta.clone(), janela, cx);
        if self.vigilia == Vigilia::Ligada {
            self.acompanhar(pasta, janela, cx);
        }
        self.trazer_os_que_esperavam(janela, cx);
    }

    fn copiar_o_dia(&self, pasta: Arc<Path>, janela: &mut Window, cx: &mut Context<Self>) {
        let copiando =
            cx.background_spawn(async move { Biblioteca::abrir(&*pasta, autor())?.copiar_o_dia() });
        cx.spawn_in(janela, async move |tela, cx| {
            if let Err(erro) = copiando.await {
                let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                    let frase = format!("A cópia de hoje não foi feita: {erro}");
                    tela.avisar(Aviso::erro(frase), janela, cx);
                });
            }
        })
        .detach();
    }

    fn acompanhar(&mut self, pasta: Arc<Path>, janela: &mut Window, cx: &mut Context<Self>) {
        let abrindo = cx.background_spawn(async move { Leitor::abrir(&*pasta)?.vigia() });
        self.espera = cx.spawn_in(janela, async move |tela, cx| {
            let mut vigia = abrindo.await;
            while let Ok(mut acordado) = vigia {
                let espera = cx.background_spawn(async move {
                    let mudou = acordado.esperar(LIMITE_DA_ESPERA);
                    (mudou, acordado)
                });
                let (mudou, de_volta) = espera.await;
                let na_tela = tela.update_in(cx, |tela, janela, cx| {
                    if matches!(mudou, Ok(true)) {
                        tela.ver_o_que_mudou(janela, cx);
                    }
                });
                if na_tela.is_err() {
                    return;
                }
                vigia = mudou.map(|_| de_volta);
            }
        });
    }

    pub(super) fn contar(&mut self, cx: &mut Context<Self>) {
        let Some(pasta) = self.pasta.clone() else {
            return;
        };
        let contando = cx.background_spawn(async move { Contagens::ler(&pasta) });
        self.contagem = cx.spawn(async move |tela, cx| {
            let contadas = contando.await;
            let _a_janela_fechou = tela.update(cx, |tela, cx| match contadas {
                Ok(contagens) => {
                    tela.contagens = Some(contagens);
                    cx.notify();
                }
                Err(erro) => tela.trocar_situacao(Situacao::Parada(erro), cx),
            });
        });
    }

    pub(super) fn reler(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.ler_o_lugar(janela, cx);
        self.contar(cx);
    }

    pub(super) fn ler_o_lugar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(pasta) = self.pasta.clone() else {
            return;
        };
        let (lugar, nomes) = (self.lugar, self.nomes.clone());
        let lendo = cx.background_spawn(async move { Retrato::ler(&pasta, lugar, nomes) });
        self.leitura = cx.spawn_in(janela, async move |tela, cx| {
            let lido = lendo.await;
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| match lido {
                Ok(retrato) => tela.mostrar(retrato, janela, cx),
                Err(erro) => tela.trocar_situacao(Situacao::Parada(erro), cx),
            });
        });
    }

    fn mostrar(&mut self, retrato: Retrato, janela: &mut Window, cx: &mut Context<Self>) {
        let antes = match &self.situacao {
            Situacao::Aberta(antes) if antes.lugar == retrato.lugar => Some(antes),
            _ => None,
        };
        let continua_no_lugar = antes.is_some();
        let escolhidos = antes
            .map(|antes| antes.lista.escolhidos(self.mosaico.read(cx).selecao()))
            .unwrap_or_default();
        let selecao = retrato.lista.onde_estao(&escolhidos);
        self.mosaico.update(cx, |mosaico, cx| {
            mosaico.trocar_acervo(retrato.lista.clone(), janela, cx);
            mosaico.trocar_selecao(selecao, cx);
            if !continua_no_lugar {
                mosaico.rolar_ate(0.0, cx);
            }
        });
        self.lugar = retrato.lugar;
        self.trocar_situacao(Situacao::Aberta(Box::new(retrato)), cx);
    }

    pub(super) fn criar_biblioteca(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.abrir_com(janela, cx, |endereco| endereco.criar().map(Some));
    }

    pub(super) fn procurar_biblioteca(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let escolha = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Abrir biblioteca".into()),
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let Ok(Ok(Some(pastas))) = escolha.await else {
                return;
            };
            let Some(pasta) = pastas.into_iter().next() else {
                return;
            };
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                tela.abrir_com(janela, cx, move |endereco| {
                    endereco.trocar(&pasta).map(Some)
                });
            });
        })
        .detach();
    }
}
