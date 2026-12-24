#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use std::io::Cursor;
use std::time::Duration;

use apoio::{Acervo, Prova};
use gpui::{
    ClipboardItem, Image, ImageFormat, Modifiers, MouseButton, MouseDownEvent, Pixels,
    PlatformInput, Point, TestAppContext, point, px, size,
};
use image::{Rgb, RgbImage};
use rookery::store::{Consulta, Lugar};

const PRIMEIRA_FOTO: Point<Pixels> = point(px(260.0), px(110.0));
const CRIAR_PASTA: &str = "cmd-shift-n";
const TECLAS_DO_MOSAICO: [&str; 14] = [
    "backspace",
    "delete",
    "cmd-backspace",
    "cmd-v",
    "cmd-z",
    "cmd-a",
    CRIAR_PASTA,
    "f",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
];
const BOTAO_DA_BARRA: Point<Pixels> = point(px(96.0), px(28.0));
const LARGURA_LARGA: f32 = 1400.0;
const LARGURA_ESTREITA: f32 = 700.0;
const LARGURA_COMPACTA: f32 = 400.0;
const ALTURA: Pixels = px(700.0);
const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));
const LISTA: &str = "Copiar a lista do que ficou de fora?";
const PERGUNTA: &str = "Mover 1 item para a lixeira?";

fn copiar_imagem(prova: &Prova) {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(64, 48, Rgb([0, 93, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a imagem cabe na memória");
    let imagem = Image::from_bytes(ImageFormat::Png, bytes.into_inner());
    prova
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&imagem));
}

fn dar_tempo(prova: &mut Prova) {
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(5));
        prova.cx.executor().advance_clock(Duration::from_millis(50));
        prova.cx.run_until_parked();
    }
}

fn contar(acervo: &Acervo, lugar: Lugar) -> usize {
    let consulta = Consulta {
        lugar,
        ..Consulta::default()
    };
    acervo
        .biblioteca()
        .leitor()
        .and_then(|leitor| leitor.contar(&consulta))
        .expect("a biblioteca responde")
}

fn com_uma_foto_escolhida(acervo: &Acervo, cx: &mut TestAppContext) -> Prova {
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    copiar_imagem(&prova);
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova
}

fn nada_mudou(acervo: &Acervo, prova: &mut Prova, tecla: &str) {
    assert_eq!(prova.escolhidos(), ["pega"], "{tecla} mudou a escolha");
    assert_eq!(contar(acervo, Lugar::Lixeira), 0, "{tecla} excluiu");
    assert_eq!(contar(acervo, Lugar::Biblioteca), 2, "{tecla} guardou");
}

#[gpui::test]
fn com_a_pergunta_aberta_as_teclas_nao_chegam_as_fotos(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens[1..]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    prova.teclar("backspace");
    prova.esperar_texto("Dialog", PERGUNTA);
    for tecla in TECLAS_DO_MOSAICO {
        prova.teclar(tecla);
        dar_tempo(&mut prova);
        nada_mudou(&acervo, &mut prova, tecla);
        assert_eq!(
            prova.nomes("Dialog"),
            [PERGUNTA],
            "{tecla} mexeu na pergunta"
        );
    }
}

#[gpui::test]
fn com_a_lista_do_que_ficou_de_fora_as_teclas_nao_chegam_as_fotos(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens[1..]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    prova.soltar(MEIO_DO_PAINEL, &[acervo.pasta().join("sumiu.txt")]);
    prova.esperar_texto("Dialog", LISTA);
    for tecla in TECLAS_DO_MOSAICO {
        prova.teclar(tecla);
        dar_tempo(&mut prova);
        nada_mudou(&acervo, &mut prova, tecla);
        assert_eq!(prova.nomes("Dialog"), [LISTA], "{tecla} mexeu na lista");
    }
}

#[gpui::test]
fn com_o_menu_aberto_as_teclas_nao_chegam_as_fotos(cx: &mut TestAppContext) {
    for tecla in TECLAS_DO_MOSAICO {
        let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
        let mut prova = com_uma_foto_escolhida(&acervo, cx);
        prova.clicar(MouseButton::Right, PRIMEIRA_FOTO);
        prova.esperar_texto("MenuItem", "Mover para a lixeira");
        prova.teclar(tecla);
        dar_tempo(&mut prova);
        nada_mudou(&acervo, &mut prova, tecla);
    }
}

fn mudar_a_largura(prova: &mut Prova, largura: f32) {
    prova.cx.simulate_resize(size(px(largura), ALTURA));
    dar_tempo(prova);
}

fn abrir_a_barra_por_cima(prova: &mut Prova, largura: f32) {
    mudar_a_largura(prova, largura);
    assert!(!barra_a_vista(prova), "a barra já estava aberta");
    let botao = prova
        .nomes("Button")
        .into_iter()
        .find(|nome| nome.ends_with(" a barra"))
        .expect("há um botão para a barra");
    prova.acionar(&botao);
    dar_tempo(prova);
    assert!(barra_a_vista(prova), "{botao} não abriu a barra");
}

fn barra_a_vista(prova: &mut Prova) -> bool {
    prova.nomes("Button").iter().any(|nome| nome == "Recentes")
}

fn as_teclas_nao_passam_da_barra(acervo: &Acervo, prova: &mut Prova) {
    for tecla in TECLAS_DO_MOSAICO {
        if tecla == CRIAR_PASTA {
            continue;
        }
        assert!(barra_a_vista(prova), "a barra fechou antes de {tecla}");
        prova.teclar(tecla);
        dar_tempo(prova);
        nada_mudou(acervo, prova, tecla);
    }
    prova.teclar("enter");
    dar_tempo(prova);
    nada_mudou(acervo, prova, "enter");
}

fn conferir_as_teclas_com_a_barra_por_cima(largura: f32, cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    abrir_a_barra_por_cima(&mut prova, largura);
    as_teclas_nao_passam_da_barra(&acervo, &mut prova);
}

#[gpui::test]
fn com_a_barra_por_cima_as_teclas_nao_chegam_as_fotos(cx: &mut TestAppContext) {
    conferir_as_teclas_com_a_barra_por_cima(LARGURA_ESTREITA, cx);
}

#[gpui::test]
fn na_janela_compacta_as_teclas_tambem_nao_passam_da_barra(cx: &mut TestAppContext) {
    conferir_as_teclas_com_a_barra_por_cima(LARGURA_COMPACTA, cx);
}

fn conferir_o_tab_na_barra_por_cima(largura: f32, cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    abrir_a_barra_por_cima(&mut prova, largura);
    assert_eq!(prova.em_foco().as_deref(), Some("Tudo"));
    for lugar in ["Entrada", "Recentes"] {
        prova.teclar("tab");
        dar_tempo(&mut prova);
        assert!(barra_a_vista(&mut prova), "a barra fechou antes de {lugar}");
        assert_eq!(prova.em_foco().as_deref(), Some(lugar));
    }
    nada_mudou(&acervo, &mut prova, "tab");
}

#[gpui::test]
fn o_tab_anda_pela_barra_que_abriu_por_cima(cx: &mut TestAppContext) {
    conferir_o_tab_na_barra_por_cima(LARGURA_ESTREITA, cx);
}

#[gpui::test]
fn na_janela_compacta_o_tab_tambem_anda_pela_barra(cx: &mut TestAppContext) {
    conferir_o_tab_na_barra_por_cima(LARGURA_COMPACTA, cx);
}

#[gpui::test]
fn fechar_a_barra_devolve_o_foco_ao_botao_que_a_abriu(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    abrir_a_barra_por_cima(&mut prova, LARGURA_ESTREITA);
    prova.teclar("escape");
    dar_tempo(&mut prova);
    assert!(!barra_a_vista(&mut prova));
    assert_eq!(prova.em_foco().as_deref(), Some("Mostrar a barra"));
    prova.teclar("enter");
    dar_tempo(&mut prova);
    prova.teclar("shift-tab");
    assert_eq!(prova.em_foco().as_deref(), Some("Esconder a barra"));
    prova.teclar("enter");
    dar_tempo(&mut prova);
    assert!(!barra_a_vista(&mut prova));
    assert_eq!(prova.em_foco().as_deref(), Some("Mostrar a barra"));
}

#[gpui::test]
fn abrir_a_barra_com_o_mouse_tambem_tira_as_teclas_das_fotos(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    mudar_a_largura(&mut prova, LARGURA_ESTREITA);
    prova.ir_ate("Itens");
    prova.clicar(MouseButton::Left, BOTAO_DA_BARRA);
    dar_tempo(&mut prova);
    as_teclas_nao_passam_da_barra(&acervo, &mut prova);
}

#[gpui::test]
fn fechar_a_barra_devolve_as_teclas_com_a_mesma_escolha(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    abrir_a_barra_por_cima(&mut prova, LARGURA_ESTREITA);
    prova.teclar("escape");
    dar_tempo(&mut prova);
    assert!(!barra_a_vista(&mut prova));
    nada_mudou(&acervo, &mut prova, "esc");
    prova.ir_ate("Itens");
    prova.teclar("backspace");
    prova.esperar_itens(&["gralha"]);
}

#[gpui::test]
fn levar_o_foco_as_fotos_fecha_a_barra_que_esta_por_cima(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    abrir_a_barra_por_cima(&mut prova, LARGURA_ESTREITA);
    prova.ir_ate("Itens");
    dar_tempo(&mut prova);
    assert!(!barra_a_vista(&mut prova));
    nada_mudou(&acervo, &mut prova, "tab");
    prova.teclar("end");
    assert_eq!(prova.escolhidos(), ["gralha"]);
}

#[gpui::test]
fn com_a_barra_ao_lado_das_fotos_as_teclas_valem(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["corvo", "gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova.ir_ate("Recentes");
    prova.ir_ate("Itens");
    prova.teclar("backspace");
    prova.esperar_itens(&["corvo", "gralha"]);
    abrir_a_barra_por_cima(&mut prova, LARGURA_ESTREITA);
    mudar_a_largura(&mut prova, LARGURA_LARGA);
    assert!(barra_a_vista(&mut prova));
    copiar_imagem(&prova);
    prova.teclar("cmd-v");
    prova.esperar("a imagem colada", |_| {
        contar(&acervo, Lugar::Biblioteca) == 3
    });
}

#[gpui::test]
fn a_pergunta_fecha_o_menu_que_a_pessoa_abriu_enquanto_ela_vinha(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens[1..]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    prova.teclar_sem_andar("backspace");
    let botao_direito = MouseDownEvent {
        button: MouseButton::Right,
        position: PRIMEIRA_FOTO,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    prova.cx.update(|janela, cx| {
        janela.dispatch_event(PlatformInput::MouseDown(botao_direito), cx);
    });
    prova.esperar_texto("Dialog", PERGUNTA);
    dar_tempo(&mut prova);
    assert!(prova.nomes("Menu").is_empty());
    prova.teclar("escape");
    dar_tempo(&mut prova);
    assert!(prova.nomes("Dialog").is_empty());
    nada_mudou(&acervo, &mut prova, "esc");
}

#[gpui::test]
fn apertar_apagar_duas_vezes_pergunta_uma_vez(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens[1..]);
    let mut prova = com_uma_foto_escolhida(&acervo, cx);
    prova.teclar_sem_andar("backspace");
    prova.teclar_sem_andar("backspace");
    prova.esperar_texto("Dialog", PERGUNTA);
    dar_tempo(&mut prova);
    prova.teclar("escape");
    dar_tempo(&mut prova);
    assert!(prova.nomes("Dialog").is_empty());
    assert_eq!(prova.em_foco().as_deref(), Some("Itens"));
    nada_mudou(&acervo, &mut prova, "esc");
}
