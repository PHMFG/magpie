use std::collections::HashSet;

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, Focusable, IntoElement, ParentElement, Pixels,
    Point, Render, Styled, Window, div, px,
};
use rookery::cli::contar;
use rookery::store::{Biblioteca, Erro, ItemId, Ordem, PastaId};
use rookery::tokens::{Cor, espaco, texto};
use rookery::ui::{
    Aviso, BotaoDeIcone, Campo, ComTema, Dialogo, Entrada, Icone, ItemDeMenu, Natureza, Segmentado,
    Texto, migrar,
};

use super::levados::Levados;
use super::menu::ligado;
use super::{Situacao, Tela};
use crate::importar::Importacao;
use crate::lugar::Lugar;
use crate::pastas::{
    Apagada, Arrumacao, Arvore, Conteudo, Destino, adicionar, apagar, criar_com, mover, o_que_tem,
    tirar,
};

const NOVA: &str = "Nova pasta";
const SEM_MAE: &str = "Fora das outras pastas";
const DESTINOS: [(Destino, &str, &str); 2] = [
    (
        Destino::Biblioteca,
        "Manter na biblioteca",
        "Os itens continuam em Tudo e nas outras pastas.",
    ),
    (
        Destino::Lixeira,
        "Mover para a lixeira",
        "Ficam os que estão em outra pasta ou em uma página.",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Modo {
    Adicionar,
    Mover { de: PastaId },
}

impl Modo {
    fn arrumar(
        self,
        biblioteca: &mut Biblioteca,
        itens: &[ItemId],
        pasta: PastaId,
    ) -> Result<Arrumacao, Erro> {
        match self {
            Self::Adicionar => adicionar(biblioteca, itens, pasta),
            Self::Mover { de } => mover(biblioteca, itens, de, pasta),
        }
    }
}

struct Alvo {
    pasta: PastaId,
    nome: String,
}

struct Chegaram {
    ordens: HashSet<Ordem>,
    alvo: Alvo,
    arrumacao: Arrumacao,
}

struct Partida {
    lugar: Bounds<Pixels>,
    cor: Cor,
}

struct EscolhaDoDestino {
    destino: Destino,
}

impl Render for EscolhaDoDestino {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let escolhido = DESTINOS
            .iter()
            .position(|(destino, ..)| *destino == self.destino)
            .unwrap_or_default();
        let opcoes = DESTINOS.iter().fold(
            Segmentado::novo("destino", "O que fazer com os itens", escolhido),
            |opcoes, (_, nome, _)| opcoes.opcao(*nome),
        );
        let escolher = cx.processor(|escolha: &mut Self, qual: usize, _, cx| {
            escolha.destino = DESTINOS[qual].0;
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(espaco::E8))
            .child(opcoes.ao_escolher(escolher))
            .child(
                Texto::novo(DESTINOS[escolhido].2, texto::ROTULO_PEQUENO)
                    .cor(cx.tema().texto.medio),
            )
    }
}

impl Tela {
    fn arvore(&self) -> Option<&Arvore> {
        match &self.situacao {
            Situacao::Aberta(retrato) => Some(&retrato.pastas),
            _ => None,
        }
    }

    fn alvo(&self, pasta: PastaId) -> Alvo {
        Alvo {
            pasta,
            nome: self.nome_da_pasta(pasta),
        }
    }

    fn nome_da_pasta(&self, pasta: PastaId) -> String {
        self.arvore()
            .and_then(|arvore| arvore.achar(pasta))
            .map(|galho| galho.nome.clone())
            .unwrap_or_default()
    }

    pub(super) fn receber_na_pasta(
        &mut self,
        pasta: PastaId,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.lugar == Lugar::Lixeira {
            let aviso = Aviso::novo("Traga o item de volta antes de pôr em uma pasta.");
            return self.avisar(aviso, janela, cx);
        }
        let modo = match self.lugar.destino() {
            Some(de) if !janela.modifiers().alt => Modo::Mover { de },
            _ => Modo::Adicionar,
        };
        self.arrumar(modo, self.alvo(pasta), None, janela, cx);
    }

    fn levar_para(
        &mut self,
        modo: Modo,
        pasta: PastaId,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let partida = self.de_onde_partem(cx);
        self.arrumar(modo, self.alvo(pasta), partida, janela, cx);
    }

    fn arrumar(
        &mut self,
        modo: Modo,
        alvo: Alvo,
        partida: Option<Partida>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ordens = self.escolhidos(cx);
        if ordens.is_empty() {
            return;
        }
        self.gravar(
            janela,
            cx,
            move |biblioteca| {
                let levados = Levados::achar(biblioteca, ordens)?;
                let arrumacao = modo.arrumar(biblioteca, &levados.itens, alvo.pasta)?;
                Ok(Chegaram {
                    ordens: levados.ordens,
                    alvo,
                    arrumacao,
                })
            },
            move |tela, chegaram, janela, cx| {
                tela.dizer_que_chegaram(modo, chegaram, partida, janela, cx);
            },
        );
    }

    fn dizer_que_chegaram(
        &mut self,
        modo: Modo,
        chegaram: Chegaram,
        partida: Option<Partida>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Chegaram {
            ordens,
            alvo: Alvo { pasta, nome },
            arrumacao,
        } = chegaram;
        if arrumacao.mudados() == 0 {
            let aviso = Aviso::novo(dizer_que_ja_estava(ordens.len(), &nome));
            return self.avisar(aviso, janela, cx);
        }
        if let Some(partida) = partida {
            let cores = [partida.cor; 3];
            migrar(partida.lugar, pasta.to_string(), cores, janela, cx);
        }
        let frase = dizer_ida(modo, arrumacao.mudados(), &nome);
        self.oferecer_arrumacao_de_volta(frase, ordens, arrumacao, janela, cx);
    }

    fn tirar_escolhidos(&mut self, pasta: PastaId, janela: &mut Window, cx: &mut Context<Self>) {
        let ordens = self.escolhidos(cx);
        if ordens.is_empty() {
            return;
        }
        let nome = self.nome_da_pasta(pasta);
        self.gravar(
            janela,
            cx,
            move |biblioteca| {
                let levados = Levados::achar(biblioteca, ordens)?;
                let arrumacao = tirar(biblioteca, &levados.itens, pasta)?;
                Ok((levados.ordens, arrumacao))
            },
            move |tela, (ordens, arrumacao), janela, cx| {
                let itens = contar(arrumacao.mudados(), "item tirado", "itens tirados");
                let frase = format!("{itens} de {nome}.");
                tela.oferecer_arrumacao_de_volta(frase, ordens, arrumacao, janela, cx);
            },
        );
    }

    fn oferecer_arrumacao_de_volta(
        &mut self,
        frase: String,
        ordens: HashSet<Ordem>,
        arrumacao: Arrumacao,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saindo = ordens;
        let voltar = ligado(cx, move |tela, janela, cx| {
            let arrumacao = arrumacao.clone();
            tela.gravar(
                janela,
                cx,
                move |biblioteca| arrumacao.desfazer(biblioteca),
                |_, (), _, _| {},
            );
        });
        self.avisar(Aviso::novo(frase).oferecer("Desfazer", voltar), janela, cx);
    }

    fn de_onde_partem(&self, cx: &App) -> Option<Partida> {
        let mosaico = self.mosaico.read(cx);
        let foto = mosaico
            .selecao()
            .indices()
            .find_map(|indice| mosaico.foto(indice))?;
        Some(Partida {
            lugar: foto.origem(),
            cor: foto.cor(),
        })
    }

    pub(super) fn entradas_das_pastas(&self, cx: &Context<Self>) -> Vec<Entrada> {
        let adicionar = ItemDeMenu::novo("Adicionar à pasta")
            .icone(Icone::Pasta)
            .atalho("F")
            .submenu(self.pastas_para_escolher(Modo::Adicionar, cx));
        let Lugar::Pasta(aberta) = self.lugar else {
            return vec![adicionar.into()];
        };
        let mover = Modo::Mover { de: aberta };
        vec![
            adicionar.into(),
            ItemDeMenu::novo("Mover para a pasta")
                .icone(Icone::Direita)
                .submenu(self.pastas_para_escolher(mover, cx))
                .into(),
            ItemDeMenu::novo(format!("Tirar de {}", self.nome_da_pasta(aberta)))
                .icone(Icone::Menos)
                .ao_escolher(ligado(cx, move |tela, janela, cx| {
                    tela.tirar_escolhidos(aberta, janela, cx);
                }))
                .into(),
        ]
    }

    fn pastas_para_escolher(&self, modo: Modo, cx: &Context<Self>) -> Vec<Entrada> {
        let nova = ItemDeMenu::novo(NOVA)
            .icone(Icone::Mais)
            .ao_escolher(ligado(cx, move |tela, janela, cx| {
                tela.perguntar_nome_para_guardar(modo, janela, cx);
            }));
        let mut entradas = vec![nova.into()];
        let Some(arvore) = self.arvore() else {
            return entradas;
        };
        let outras = arvore
            .galhos()
            .iter()
            .filter(|galho| self.lugar != Lugar::Pasta(galho.id));
        for galho in outras {
            let pasta = galho.id;
            entradas.push(
                ItemDeMenu::novo(arvore.nome_com_a_mae(galho))
                    .icone(Icone::Pasta)
                    .ao_escolher(ligado(cx, move |tela, janela, cx| {
                        tela.levar_para(modo, pasta, janela, cx);
                    }))
                    .into(),
            );
        }
        entradas
    }

    pub(super) fn escolher_pasta(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.lugar == Lugar::Lixeira || self.escolhidos(cx).is_empty() {
            return;
        }
        let ponto = self.de_onde_partem(cx).map_or_else(
            || Bounds::new(Point::default(), janela.viewport_size()).center(),
            |partida| partida.lugar.center(),
        );
        let entradas = self.pastas_para_escolher(Modo::Adicionar, cx);
        self.mostrar_menu(entradas, ponto, janela, cx);
    }

    pub(super) fn abrir_menu_da_pasta(
        &mut self,
        pasta: PastaId,
        ponto: Point<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entradas = vec![
            ItemDeMenu::novo("Nova pasta dentro")
                .icone(Icone::Mais)
                .ao_escolher(ligado(cx, move |tela, janela, cx| {
                    tela.perguntar_nome_da_nova(Some(pasta), janela, cx);
                }))
                .into(),
            ItemDeMenu::novo("Renomear")
                .icone(Icone::Editar)
                .ao_escolher(ligado(cx, move |tela, janela, cx| {
                    tela.perguntar_nome_novo(pasta, janela, cx);
                }))
                .into(),
            self.entrada_de_mudar_de_lugar(pasta, cx).into(),
            Entrada::Divisor,
            ItemDeMenu::novo("Apagar a pasta")
                .icone(Icone::Lixeira)
                .natureza(Natureza::Apagar)
                .ao_escolher(ligado(cx, move |tela, janela, cx| {
                    tela.conferir_antes_de_apagar(pasta, janela, cx);
                }))
                .into(),
        ];
        self.menu_da_pasta.update(cx, |menu, cx| {
            menu.trocar_entradas(entradas, cx);
            menu.abrir_em(ponto, janela, cx);
        });
    }

    fn entrada_de_mudar_de_lugar(&self, pasta: PastaId, cx: &Context<Self>) -> ItemDeMenu {
        let mudar = ItemDeMenu::novo("Pôr dentro de").icone(Icone::Pasta);
        let Some(arvore) = self.arvore() else {
            return mudar.desativado("A biblioteca não está aberta.");
        };
        let mae = arvore.achar(pasta).and_then(|galho| galho.mae);
        let dela = arvore.com_as_de_dentro(pasta);
        let ir_para = |nova: Option<PastaId>| {
            ligado(cx, move |tela, janela, cx| {
                tela.mudar_de_lugar(pasta, nova, janela, cx);
            })
        };
        let fora = mae.map(|_| {
            ItemDeMenu::novo(SEM_MAE)
                .icone(Icone::Biblioteca)
                .ao_escolher(ir_para(None))
        });
        let outras = arvore
            .galhos()
            .iter()
            .filter(|galho| Some(galho.id) != mae && !dela.contains(galho))
            .map(|galho| {
                ItemDeMenu::novo(arvore.nome_com_a_mae(galho))
                    .icone(Icone::Pasta)
                    .ao_escolher(ir_para(Some(galho.id)))
            });
        let lugares: Vec<Entrada> = fora.into_iter().chain(outras).map(Entrada::from).collect();
        if lugares.is_empty() {
            mudar.desativado("Não há outra pasta.")
        } else {
            mudar.submenu(lugares)
        }
    }

    fn mudar_de_lugar(
        &mut self,
        pasta: PastaId,
        nova: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let antiga = self
            .arvore()
            .and_then(|arvore| arvore.achar(pasta))
            .and_then(|galho| galho.mae);
        let nome = self.nome_da_pasta(pasta);
        let frase = match nova {
            Some(mae) => format!("{nome} agora fica em {}.", self.nome_da_pasta(mae)),
            None => format!("{nome} agora fica fora das outras pastas."),
        };
        self.gravar(
            janela,
            cx,
            move |biblioteca| biblioteca.mover_pasta(pasta, nova),
            move |tela, (), janela, cx| {
                let voltar = ligado(cx, move |tela, janela, cx| {
                    tela.gravar(
                        janela,
                        cx,
                        move |biblioteca| biblioteca.mover_pasta(pasta, antiga),
                        |_, (), _, _| {},
                    );
                });
                tela.avisar(Aviso::novo(frase).oferecer("Desfazer", voltar), janela, cx);
            },
        );
    }

    pub(super) fn criar_pasta(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.pasta.is_some() {
            self.perguntar_nome_da_nova(None, janela, cx);
        }
    }

    fn perguntar_nome_da_nova(
        &mut self,
        dentro_de: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let frase = match dentro_de {
            Some(mae) => format!("Ela fica dentro de {}.", self.nome_da_pasta(mae)),
            None => "Ela aparece na barra, em Pastas.".to_owned(),
        };
        let pergunta = PerguntaDeNome {
            titulo: NOVA,
            frase,
            confirmar: "Criar pasta",
            nome: NOVA.to_owned(),
        };
        self.perguntar_nome(pergunta, janela, cx, move |tela, nome, janela, cx| {
            tela.gravar(
                janela,
                cx,
                move |biblioteca| biblioteca.criar_pasta(&nome, dentro_de),
                |_, _, _, _| {},
            );
        });
    }

    fn perguntar_nome_para_guardar(
        &mut self,
        modo: Modo,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ordens = self.escolhidos(cx);
        if ordens.is_empty() {
            return;
        }
        let itens = contar(ordens.len(), "item escolhido", "itens escolhidos");
        let pergunta = PerguntaDeNome {
            titulo: NOVA,
            frase: format!("Ela já nasce com {itens}."),
            confirmar: "Criar pasta",
            nome: NOVA.to_owned(),
        };
        self.perguntar_nome(pergunta, janela, cx, move |tela, nome, janela, cx| {
            let ordens = ordens.clone();
            tela.gravar(
                janela,
                cx,
                move |biblioteca| {
                    let levados = Levados::achar(biblioteca, ordens)?;
                    let (pasta, arrumacao) = criar_com(biblioteca, &nome, |biblioteca, pasta| {
                        modo.arrumar(biblioteca, &levados.itens, pasta)
                    })?;
                    let nome = nome_guardado(biblioteca, pasta).unwrap_or(nome);
                    Ok(Chegaram {
                        ordens: levados.ordens,
                        alvo: Alvo { pasta, nome },
                        arrumacao,
                    })
                },
                move |tela, chegaram, janela, cx| {
                    tela.dizer_que_chegaram(modo, chegaram, None, janela, cx);
                },
            );
        });
    }

    fn perguntar_nome_novo(&mut self, pasta: PastaId, janela: &mut Window, cx: &mut Context<Self>) {
        let pergunta = PerguntaDeNome {
            titulo: "Renomear a pasta",
            frase: "Os itens continuam nela.".to_owned(),
            confirmar: "Renomear",
            nome: self.nome_da_pasta(pasta),
        };
        self.perguntar_nome(pergunta, janela, cx, move |tela, nome, janela, cx| {
            tela.gravar(
                janela,
                cx,
                move |biblioteca| biblioteca.renomear_pasta(pasta, &nome),
                |_, (), _, _| {},
            );
        });
    }

    fn perguntar_nome(
        &mut self,
        pergunta: PerguntaDeNome,
        janela: &mut Window,
        cx: &mut Context<Self>,
        ao_responder: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let campo = cx.new(|cx| {
            let mut campo = Campo::novo("Nome da pasta", cx).com_texto(&pergunta.nome, cx);
            campo.escolher_tudo(janela, cx);
            campo
        });
        let (escrito, foco) = (campo.clone(), campo.focus_handle(cx));
        self.perguntar(
            move |cx| {
                Dialogo::novo(pergunta.titulo, pergunta.frase, pergunta.confirmar, cx)
                    .conteudo(campo, Some(foco))
            },
            move |tela, janela, cx| {
                let nome = escrito.read(cx).texto(cx).to_owned();
                ao_responder(tela, nome, janela, cx);
            },
            janela,
            cx,
        );
    }

    fn conferir_antes_de_apagar(
        &mut self,
        pasta: PastaId,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.gravar(
            janela,
            cx,
            move |biblioteca| o_que_tem(&biblioteca.leitor()?, pasta),
            move |tela, conteudo, janela, cx| {
                tela.perguntar_antes_de_apagar(pasta, conteudo, janela, cx);
            },
        );
    }

    fn perguntar_antes_de_apagar(
        &mut self,
        pasta: PastaId,
        conteudo: Conteudo,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.perguntando(cx) {
            return;
        }
        let titulo = format!("Apagar a pasta {}?", self.nome_da_pasta(pasta));
        let escolha = cx.new(|_| EscolhaDoDestino {
            destino: Destino::default(),
        });
        let na_tela = (conteudo.itens > 0).then(|| escolha.clone());
        self.perguntar(
            move |cx| {
                let dialogo = Dialogo::novo(titulo, dizer_conteudo(conteudo), "Apagar a pasta", cx)
                    .natureza(Natureza::Apagar);
                match na_tela {
                    Some(escolha) => dialogo.conteudo(escolha, None),
                    None => dialogo,
                }
            },
            move |tela, janela, cx| {
                let destino = escolha.read(cx).destino;
                tela.apagar_a_pasta(pasta, destino, janela, cx);
            },
            janela,
            cx,
        );
        self.pasta_da_pergunta = Some(pasta);
    }

    fn pode_sair(&self, pasta: PastaId, cx: &App) -> bool {
        let Some((arvore, na_pergunta)) = self.arvore().zip(self.pasta_da_pergunta) else {
            return false;
        };
        let saindo = arvore.com_as_de_dentro(na_pergunta);
        self.perguntando(cx) && saindo.iter().any(|galho| galho.id == pasta)
    }

    pub(super) fn destino_que_fica(&self, cx: &App) -> Option<PastaId> {
        self.lugar
            .destino()
            .filter(|pasta| !self.pode_sair(*pasta, cx))
    }

    pub(super) fn dizer_onde_ficou(&self, importacao: &Importacao) -> Option<String> {
        let destino = importacao.destino();
        if destino == self.lugar.destino() || importacao.guardados() == 0 {
            return None;
        }
        match destino {
            Some(pasta) => {
                let galho = self.arvore()?.achar(pasta)?;
                Some(format!("em {}", galho.nome))
            }
            None if importacao.trouxe_pastas() => Some("na biblioteca".to_owned()),
            None => Some("na Entrada".to_owned()),
        }
    }

    fn apagar_a_pasta(
        &mut self,
        pasta: PastaId,
        destino: Destino,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let nome = self.nome_da_pasta(pasta);
        self.gravar(
            janela,
            cx,
            move |biblioteca| apagar(biblioteca, pasta, destino),
            move |tela, apagada, janela, cx| {
                tela.sair_da_apagada(&apagada);
                let frase = match apagada.na_lixeira.len() {
                    0 => format!("Pasta {nome} apagada."),
                    itens => format!(
                        "Pasta {nome} apagada, {} na lixeira.",
                        contar(itens, "item", "itens")
                    ),
                };
                let voltar = ligado(cx, move |tela, janela, cx| {
                    let apagada = apagada.clone();
                    tela.gravar(
                        janela,
                        cx,
                        move |biblioteca| apagada.trazer(biblioteca),
                        |_, (), _, _| {},
                    );
                });
                tela.avisar(Aviso::novo(frase).oferecer("Desfazer", voltar), janela, cx);
            },
        );
    }

    fn sair_da_apagada(&mut self, apagada: &Apagada) {
        if let Lugar::Pasta(aberta) = self.lugar
            && apagada.pastas.contains(&aberta)
        {
            self.lugar = apagada.mae.map_or(Lugar::Tudo, Lugar::Pasta);
        }
    }
}

struct PerguntaDeNome {
    titulo: &'static str,
    frase: String,
    confirmar: &'static str,
    nome: String,
}

fn nome_guardado(biblioteca: &Biblioteca, pasta: PastaId) -> Option<String> {
    let arvore = Arvore::ler(&biblioteca.leitor().ok()?).ok()?;
    arvore.achar(pasta).map(|galho| galho.nome.clone())
}

fn dizer_que_ja_estava(itens: usize, pasta: &str) -> String {
    match itens {
        1 => format!("Ele já está em {pasta}."),
        _ => format!("Eles já estão em {pasta}."),
    }
}

fn dizer_ida(modo: Modo, itens: usize, pasta: &str) -> String {
    match modo {
        Modo::Adicionar => {
            let itens = contar(itens, "item adicionado", "itens adicionados");
            format!("{itens} a {pasta}.")
        }
        Modo::Mover { .. } => {
            let itens = contar(itens, "item movido", "itens movidos");
            format!("{itens} para {pasta}.")
        }
    }
}

fn dizer_conteudo(conteudo: Conteudo) -> String {
    let itens = contar(conteudo.itens, "item", "itens");
    match (conteudo.itens, conteudo.pastas) {
        (0, 0) => "Ela está vazia.".to_owned(),
        (_, 0) => format!("Ela tem {itens}."),
        (0, 1) => "Ela tem 1 pasta dentro, que sai junto.".to_owned(),
        (0, pastas) => format!("Ela tem {pastas} pastas dentro, que saem junto."),
        (_, 1) => format!("Ela tem {itens} e 1 pasta dentro, que sai junto."),
        (_, pastas) => format!("Ela tem {itens} e {pastas} pastas dentro, que saem junto."),
    }
}

pub fn botao_da_pasta(pasta: PastaId, cx: &mut Context<Tela>) -> BotaoDeIcone {
    BotaoDeIcone::novo("opcoes-da-pasta", Icone::Opcoes, "Ações da pasta").ao_clicar(cx.listener(
        move |tela, clique: &ClickEvent, janela, cx| {
            tela.abrir_menu_da_pasta(pasta, clique.position(), janela, cx);
        },
    ))
}
