#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use std::path::PathBuf;
use std::time::Duration;

use apoio::{Acervo, Prova};
use gpui::{
    ExternalPaths, FileDropEvent, MouseButton, Pixels, PlatformInput, Point, TestAppContext, point,
    px, size,
};

const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));
const FAIXA_DE_FERRAMENTAS: Point<Pixels> = point(px(600.0), px(30.0));
const AVISO: Point<Pixels> = point(px(690.0), px(858.0));
const PRIMEIRA_FOTO: Point<Pixels> = point(px(260.0), px(110.0));
const PRIMEIRA_PASTA_DA_BARRA: Point<Pixels> = point(px(60.0), px(298.0));
const FIM_DA_BARRA: Point<Pixels> = point(px(60.0), px(600.0));
const LARGURA_ESTREITA: Pixels = px(700.0);
const ALTURA: Pixels = px(900.0);
const SUBIDA_DO_AVISO: Duration = Duration::from_secs(1);
const LISTA: &str = "Copiar a lista do que ficou de fora?";
const PERGUNTA: &str = "Mover 1 item para a lixeira?";

fn com_uma_pergunta_aberta(acervo: &Acervo, cx: &mut TestAppContext) -> Prova {
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova.teclar("backspace");
    prova.esperar_texto("Dialog", PERGUNTA);
    prova
}

fn com_a_barra_por_cima(acervo: &Acervo, cx: &mut TestAppContext) -> Prova {
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.cx.simulate_resize(size(LARGURA_ESTREITA, ALTURA));
    prova.esperar("a barra se recolher", |prova| !barra_a_vista(prova));
    prova.acionar("Mostrar a barra");
    prova.esperar("a barra abrir", barra_a_vista);
    prova
}

fn barra_a_vista(prova: &mut Prova) -> bool {
    prova.nomes("Button").iter().any(|nome| nome == "Recentes")
}

fn soltar_de_uma_vez(prova: &mut Prova, primeiros: &[PathBuf], outros: &[PathBuf]) {
    let position = MEIO_DO_PAINEL;
    let entrar = |arquivos: &[PathBuf]| FileDropEvent::Entered {
        position,
        paths: ExternalPaths(arquivos.iter().cloned().collect()),
    };
    prova.cx.update(|janela, cx| {
        for evento in [
            entrar(primeiros),
            FileDropEvent::Exited,
            entrar(outros),
            FileDropEvent::Submit { position },
        ] {
            janela.dispatch_event(PlatformInput::FileDrop(evento), cx);
        }
    });
}

#[gpui::test]
fn com_uma_pergunta_aberta_o_arquivo_entra_e_a_pergunta_fica(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens);
    let corvo = acervo.foto("corvo");
    let mut prova = com_uma_pergunta_aberta(&acervo, cx);
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado.");
    assert_eq!(prova.nomes("Dialog"), [PERGUNTA]);
}

#[gpui::test]
fn responder_depois_de_soltar_so_move_o_que_a_pergunta_dizia(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens);
    let corvo = acervo.foto("corvo");
    let mut prova = com_uma_pergunta_aberta(&acervo, cx);
    let escolhido = prova.escolhidos();
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado.");
    prova.acionar_no_dialogo("Mover para a lixeira");
    let mut ficam = vec!["corvo", "gralha", "pega"];
    ficam.retain(|nome| *nome != escolhido[0]);
    prova.esperar_itens(&ficam);
}

#[gpui::test]
fn com_a_lista_do_que_ficou_de_fora_aberta_o_arquivo_entra(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let sumidos = ["um", "dois"].map(|nome| acervo.pasta().join(nome));
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &sumidos);
    prova.esperar_texto("Dialog", LISTA);
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
    assert_eq!(prova.nomes("Dialog"), [LISTA]);
}

#[gpui::test]
fn com_o_menu_aberto_o_arquivo_entra_e_o_menu_vale_para_a_mesma_foto(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_FOTO);
    prova.esperar_texto("MenuItem", "Mover para a lixeira");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
    prova.teclar("down");
    prova.teclar("enter");
    prova.esperar_itens(&["corvo"]);
}

#[gpui::test]
fn ao_lado_das_pastas_da_barra_por_cima_o_arquivo_entra(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = com_a_barra_por_cima(&acervo, cx);
    prova.soltar(FIM_DA_BARRA, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn na_pasta_da_barra_por_cima_o_arquivo_entra_nela(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    acervo
        .biblioteca()
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    let corvo = acervo.foto("corvo");
    let mut prova = com_a_barra_por_cima(&acervo, cx);
    prova.soltar(PRIMEIRA_PASTA_DA_BARRA, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
    prova.acionar("Pretas");
    prova.esperar_itens(&["corvo"]);
}

#[gpui::test]
fn na_faixa_de_ferramentas_o_arquivo_entra(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(FAIXA_DE_FERRAMENTAS, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn em_cima_de_um_aviso_o_arquivo_entra(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.clicar(MouseButton::Left, PRIMEIRA_FOTO);
    prova.teclar("backspace");
    prova.esperar_texto("Status", "1 item na lixeira.");
    prova.cx.executor().advance_clock(SUBIDA_DO_AVISO);
    prova.cx.update(|janela, _| janela.refresh());
    prova.soltar(AVISO, &[corvo]);
    prova.esperar_itens(&["corvo", "gralha"]);
}

#[gpui::test]
fn trocar_os_arquivos_no_meio_do_gesto_guarda_os_certos(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens);
    let (corvo, sabia) = (acervo.foto("corvo"), acervo.foto("sabia"));
    let mut prova = com_uma_pergunta_aberta(&acervo, cx);
    soltar_de_uma_vez(&mut prova, &[corvo], &[sabia]);
    prova.esperar_itens(&["gralha", "pega", "sabia"]);
}
