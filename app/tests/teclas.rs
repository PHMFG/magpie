#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use std::io::Cursor;
use std::time::Duration;

use apoio::{Acervo, Prova};
use gpui::{
    ClipboardItem, Image, ImageFormat, Modifiers, MouseButton, MouseDownEvent, Pixels,
    PlatformInput, Point, TestAppContext, point, px,
};
use image::{Rgb, RgbImage};
use rookery::store::{Consulta, Lugar};

const PRIMEIRA_FOTO: Point<Pixels> = point(px(260.0), px(110.0));
const TECLAS_DO_MOSAICO: [&str; 14] = [
    "backspace",
    "delete",
    "cmd-backspace",
    "cmd-v",
    "cmd-z",
    "cmd-a",
    "cmd-shift-n",
    "f",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
];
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
