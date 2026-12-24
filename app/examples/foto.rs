use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, ClipboardItem, ExternalPaths, FileDropEvent, HeadlessAppContext, Image,
    ImageFormat, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    PlatformInput, Point, point, px, size,
};
use magpie::{APP, Endereco, Vigilia, preparar, raiz};
use rookery::cli::criar_amostra;
use rookery::store::{Autor, Biblioteca, Consulta, ItemId, Leitor};
use rookery::tokens::Modo;
use rookery::ui::{Movimento, acoes, trocar_modo, trocar_movimento};

const VOLTAS: usize = 60;
const ESPERA: Duration = Duration::from_millis(5);
const PASSO: Duration = Duration::from_millis(100);
const ITENS_DA_AMOSTRA: usize = 2_481;
const ARQUIVOS_SOLTOS: usize = 128;
const SOLTOS_COM_FALHA: usize = 24;
const QUE_SUMIRAM: usize = 9;
const PASSOS_ATE_O_MEIO: usize = 24;
const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));
const VOLTAS_ATE_O_AVISO: usize = 12;
const PRIMEIRA_FOTO: Point<Pixels> = point(px(300.0), px(200.0));
const SEGUNDA_FOTO: Point<Pixels> = point(px(500.0), px(130.0));
const BOTAO_DA_LIXEIRA: Point<Pixels> = point(px(1050.0), px(30.0));
const CANTO_VAZIO: Point<Pixels> = point(px(1300.0), px(800.0));
const PASTA_NA_BARRA: Point<Pixels> = point(px(60.0), px(294.0));
const PASTA_MAE_NA_BARRA: Point<Pixels> = point(px(60.0), px(298.0));
const ALTURA_DA_LINHA_DO_MENU: f32 = 28.0;
const MEIO_DA_PRIMEIRA_LINHA: Point<Pixels> = point(px(60.0), px(18.0));
const DIVISOR_DO_MENU: f32 = 9.0;
const LIXEIRA_NA_BARRA: Point<Pixels> = point(px(60.0), px(230.0));
const MODOS: [(Modo, &str); 2] = [(Modo::Claro, "claro"), (Modo::Escuro, "escuro")];
const JANELAS: [(&str, f32, f32); 3] = [
    ("larga", 1440.0, 900.0),
    ("estreita", 760.0, 700.0),
    ("compacta", 344.0, 640.0),
];

type Resultado<T> = Result<T, Box<dyn Error>>;

fn assentar(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    for _ in 0..VOLTAS {
        cx.run_until_parked();
        std::thread::sleep(ESPERA);
        cx.advance_clock(PASSO);
        cx.update_window(janela, |_, janela, _| janela.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn guardar_fotos(fotos: &Path, provisoria: &Path) -> Resultado<()> {
    let mut biblioteca =
        Biblioteca::abrir_ou_criar(Endereco::provisorio(provisoria).criar()?, Autor::tela(APP))?;
    let mut caminhos: Vec<PathBuf> = std::fs::read_dir(fotos)?
        .map(|entrada| Ok(entrada?.path()))
        .collect::<Resultado<_>>()?;
    caminhos.sort();
    let itens = caminhos
        .iter()
        .map(|foto| Ok(biblioteca.guardar(foto)?.item()))
        .collect::<Resultado<Vec<ItemId>>>()?;
    let (referencias, passaros) = itens.split_at(itens.len() / 2);
    let mae = biblioteca.criar_pasta("Referências", None)?;
    let filha = biblioteca.criar_pasta("Pássaros", Some(mae))?;
    biblioteca.por_na_pasta(referencias, mae)?;
    biblioteca.por_na_pasta(passaros, filha)?;
    biblioteca.etiquetar(passaros, &["voo"])?;
    Ok(())
}

fn sem_janela() -> Resultado<HeadlessAppContext> {
    let letras = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(letras, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| preparar(Modo::Claro, cx))?;
    cx.update(|cx| trocar_movimento(cx, Movimento::Reduzido));
    Ok(cx)
}

fn abrir_janela(
    provisoria: &Path,
    (largura, altura): (f32, f32),
    cx: &mut HeadlessAppContext,
) -> Resultado<AnyWindowHandle> {
    let endereco = Endereco::provisorio(provisoria);
    let janela = cx.open_window(size(px(largura), px(altura)), |janela, cx| {
        raiz(endereco, Vigilia::Desligada, janela, cx)
    })?;
    Ok(janela.into())
}

fn nos_dois_modos(
    janela: AnyWindowHandle,
    saida: &str,
    cx: &mut HeadlessAppContext,
    mut arrumar: impl FnMut(&mut HeadlessAppContext) -> Resultado<()>,
) -> Resultado<()> {
    for (modo, nome) in MODOS {
        cx.update(|cx| trocar_modo(cx, modo));
        assentar(janela, cx)?;
        arrumar(cx)?;
        cx.capture_screenshot(janela)?
            .save(format!("{saida}-{nome}.png"))?;
    }
    Ok(())
}

fn fotografar(provisoria: &Path, saida: &str) -> Resultado<()> {
    let mut cx = sem_janela()?;
    for (tamanho, largura, altura) in JANELAS {
        let janela = abrir_janela(provisoria, (largura, altura), &mut cx)?;
        nos_dois_modos(janela, &format!("{saida}-{tamanho}"), &mut cx, |_| Ok(()))?;
    }
    Ok(())
}

fn passar_com_arquivos(
    janela: AnyWindowHandle,
    arquivos: &[PathBuf],
    cx: &mut HeadlessAppContext,
) -> Resultado<()> {
    let entrou = FileDropEvent::Entered {
        position: MEIO_DO_PAINEL,
        paths: ExternalPaths(arquivos.iter().cloned().collect()),
    };
    cx.update_window(janela, |_, janela, cx| {
        janela.dispatch_event(PlatformInput::FileDrop(entrou), cx);
    })?;
    Ok(())
}

fn soltar(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    let soltou = FileDropEvent::Submit {
        position: MEIO_DO_PAINEL,
    };
    cx.update_window(janela, |_, janela, cx| {
        janela.dispatch_event(PlatformInput::FileDrop(soltou), cx);
    })?;
    Ok(())
}

fn copiar_fotos(provisoria: &Path) -> Resultado<Vec<PathBuf>> {
    let biblioteca = Endereco::provisorio(provisoria)
        .achar()
        .ok_or("a biblioteca foi criada")?;
    let leitor = Leitor::abrir(biblioteca)?;
    let itens = leitor.identificadores(&Consulta::default())?;
    let soltas = provisoria.join("soltas");
    std::fs::create_dir_all(&soltas)?;
    itens
        .into_iter()
        .rev()
        .take(ARQUIVOS_SOLTOS)
        .map(|item| {
            let copia = soltas.join(leitor.ficha(item)?.nome);
            std::fs::copy(leitor.original(item)?, &copia)?;
            Ok(copia)
        })
        .collect()
}

fn fotografar_importacao(provisoria: &Path, saida: &str) -> Resultado<()> {
    let arquivos = copiar_fotos(provisoria)?;
    let mut cx = sem_janela()?;
    let (_, largura, altura) = JANELAS[0];
    let janela = abrir_janela(provisoria, (largura, altura), &mut cx)?;
    nos_dois_modos(janela, &format!("{saida}-arrastando"), &mut cx, |cx| {
        passar_com_arquivos(janela, &arquivos, cx)?;
        assentar(janela, cx)?;
        passar_com_arquivos(janela, &arquivos, cx)?;
        assentar(janela, cx)
    })?;
    nos_dois_modos(janela, &format!("{saida}-guardando"), &mut cx, |cx| {
        passar_com_arquivos(janela, &arquivos, cx)?;
        soltar(janela, cx)?;
        for _ in 0..PASSOS_ATE_O_MEIO {
            cx.background_executor().tick();
        }
        cx.update_window(janela, |_, janela, _| janela.refresh())?;
        Ok(())
    })
}

fn fotografar_de_fora(provisoria: &Path, saida: &str) -> Resultado<()> {
    let mut arquivos = copiar_fotos(provisoria)?;
    arquivos.truncate(SOLTOS_COM_FALHA);
    for sumiu in &arquivos[..QUE_SUMIRAM] {
        std::fs::remove_file(sumiu)?;
    }
    let mut cx = sem_janela()?;
    let (_, largura, altura) = JANELAS[0];
    for (modo, nome) in MODOS {
        let janela = abrir_janela(provisoria, (largura, altura), &mut cx)?;
        cx.update(|cx| trocar_modo(cx, modo));
        assentar(janela, &mut cx)?;
        passar_com_arquivos(janela, &arquivos, &mut cx)?;
        soltar(janela, &mut cx)?;
        esperar_o_aviso(janela, &mut cx)?;
        cx.capture_screenshot(janela)?
            .save(format!("{saida}-de-fora-{nome}.png"))?;
    }
    Ok(())
}

fn clicar(
    janela: AnyWindowHandle,
    botao: MouseButton,
    onde: Point<Pixels>,
    cx: &mut HeadlessAppContext,
) -> Resultado<()> {
    let modifiers = Modifiers::default();
    let eventos = [
        PlatformInput::MouseMove(MouseMoveEvent {
            position: onde,
            pressed_button: None,
            modifiers,
        }),
        PlatformInput::MouseDown(MouseDownEvent {
            button: botao,
            position: onde,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button: botao,
            position: onde,
            modifiers,
            click_count: 1,
        }),
    ];
    for evento in eventos {
        cx.update_window(janela, |_, janela, cx| {
            janela.dispatch_event(evento, cx);
        })?;
    }
    Ok(())
}

fn esperar_o_aviso(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    for _ in 0..VOLTAS_ATE_O_AVISO {
        cx.run_until_parked();
        std::thread::sleep(ESPERA);
        cx.advance_clock(PASSO);
        cx.update_window(janela, |_, janela, _| janela.refresh())?;
    }
    Ok(())
}

fn excluir_o_escolhido(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    clicar(janela, MouseButton::Left, BOTAO_DA_LIXEIRA, cx)?;
    let longe = PlatformInput::MouseMove(MouseMoveEvent {
        position: CANTO_VAZIO,
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    cx.update_window(janela, |_, janela, cx| {
        janela.dispatch_event(longe, cx);
    })?;
    esperar_o_aviso(janela, cx)
}

fn arrumar_lixeira(provisoria: &Path) -> Resultado<()> {
    let pasta = Endereco::provisorio(provisoria)
        .achar()
        .ok_or("a biblioteca foi criada")?;
    let itens = Leitor::abrir(&pasta)?.identificadores(&Consulta::default())?;
    Biblioteca::abrir(&pasta, Autor::tela(APP))?.mandar_para_lixeira(&itens[40..54])?;
    let mut caderno = Biblioteca::abrir(&pasta, Autor::tela("caderno"))?;
    caderno.dizer_usos("Viagem.md", &itens[..1])?;
    caderno.dizer_usos("Aves.md", &itens[..1])?;
    Ok(())
}

fn fotografar_lixeira(provisoria: &Path, saida: &str) -> Resultado<()> {
    arrumar_lixeira(provisoria)?;
    let mut cx = sem_janela()?;
    let (_, largura, altura) = JANELAS[0];
    let abrir = |cx: &mut HeadlessAppContext| abrir_janela(provisoria, (largura, altura), cx);
    let janela = abrir(&mut cx)?;
    nos_dois_modos(janela, &format!("{saida}-desfazer"), &mut cx, |cx| {
        clicar(janela, MouseButton::Left, SEGUNDA_FOTO, cx)?;
        excluir_o_escolhido(janela, cx)
    })?;
    let janela = abrir(&mut cx)?;
    nos_dois_modos(janela, &format!("{saida}-menu"), &mut cx, |cx| {
        clicar(janela, MouseButton::Right, PRIMEIRA_FOTO, cx)?;
        assentar(janela, cx)
    })?;
    for (modo, nome) in MODOS {
        let janela = abrir(&mut cx)?;
        cx.update(|cx| trocar_modo(cx, modo));
        assentar(janela, &mut cx)?;
        clicar(janela, MouseButton::Left, PRIMEIRA_FOTO, &mut cx)?;
        excluir_o_escolhido(janela, &mut cx)?;
        cx.capture_screenshot(janela)?
            .save(format!("{saida}-em-uso-{nome}.png"))?;
    }
    let janela = abrir(&mut cx)?;
    nos_dois_modos(janela, &format!("{saida}-lixeira"), &mut cx, |cx| {
        clicar(janela, MouseButton::Left, LIXEIRA_NA_BARRA, cx)?;
        assentar(janela, cx)?;
        clicar(janela, MouseButton::Left, SEGUNDA_FOTO, cx)?;
        assentar(janela, cx)
    })
}

fn copiar_como_imagem(foto: &Path, cx: &mut HeadlessAppContext) -> Resultado<()> {
    let imagem = Image::from_bytes(ImageFormat::Jpeg, std::fs::read(foto)?);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&imagem)));
    Ok(())
}

fn fotografar_colagem(provisoria: &Path, saida: &str) -> Resultado<()> {
    let fotos = copiar_fotos(provisoria)?;
    let mut cx = sem_janela()?;
    let (_, largura, altura) = JANELAS[0];
    for ((modo, nome), foto) in MODOS.into_iter().zip(&fotos) {
        let janela = abrir_janela(provisoria, (largura, altura), &mut cx)?;
        cx.update(|cx| trocar_modo(cx, modo));
        assentar(janela, &mut cx)?;
        clicar(janela, MouseButton::Left, PASTA_NA_BARRA, &mut cx)?;
        assentar(janela, &mut cx)?;
        copiar_como_imagem(foto, &mut cx)?;
        cx.update_window(janela, |_, janela, cx| {
            janela.dispatch_action(Box::new(acoes::Colar), cx);
        })?;
        esperar_o_aviso(janela, &mut cx)?;
        cx.capture_screenshot(janela)?
            .save(format!("{saida}-colando-{nome}.png"))?;
    }
    Ok(())
}

fn linha_do_menu(menu: Point<Pixels>, linha: u8, divisores: f32) -> Point<Pixels> {
    let abaixo = f32::from(linha) * ALTURA_DA_LINHA_DO_MENU + divisores * DIVISOR_DO_MENU;
    menu + MEIO_DA_PRIMEIRA_LINHA + point(px(0.0), px(abaixo))
}

fn abrir_pasta_mae(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    clicar(janela, MouseButton::Left, PASTA_MAE_NA_BARRA, cx)?;
    assentar(janela, cx)
}

fn abrir_menu_da_mae(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<()> {
    clicar(janela, MouseButton::Right, PASTA_MAE_NA_BARRA, cx)?;
    assentar(janela, cx)
}

fn juntar_as_de_animais(provisoria: &Path) -> Resultado<()> {
    let pasta = Endereco::provisorio(provisoria)
        .achar()
        .ok_or("a biblioteca foi criada")?;
    let mut biblioteca = Biblioteca::abrir(&pasta, Autor::tela(APP))?;
    let animais = biblioteca.criar_pasta("Animais", None)?;
    for pasta in Leitor::abrir(&pasta)?.pastas()? {
        if matches!(pasta.nome.as_str(), "gato" | "pássaro") {
            biblioteca.mover_pasta(pasta.id, Some(animais))?;
        }
    }
    Ok(())
}

fn fotografar_pastas(provisoria: &Path, saida: &str) -> Resultado<()> {
    juntar_as_de_animais(provisoria)?;
    let mut cx = sem_janela()?;
    let (_, largura, altura) = JANELAS[0];
    for (modo, nome) in MODOS {
        let mut fotografar =
            |cena: &str,
             arrumar: &dyn Fn(AnyWindowHandle, &mut HeadlessAppContext) -> Resultado<()>|
             -> Resultado<()> {
                let janela = abrir_janela(provisoria, (largura, altura), &mut cx)?;
                cx.update(|cx| trocar_modo(cx, modo));
                assentar(janela, &mut cx)?;
                abrir_pasta_mae(janela, &mut cx)?;
                arrumar(janela, &mut cx)?;
                cx.capture_screenshot(janela)?
                    .save(format!("{saida}-{cena}-{nome}.png"))?;
                Ok(())
            };
        fotografar("menu-da-pasta", &abrir_menu_da_mae)?;
        fotografar("nova-pasta", &|janela, cx| {
            abrir_menu_da_mae(janela, cx)?;
            let criar = linha_do_menu(PASTA_MAE_NA_BARRA, 0, 0.0);
            clicar(janela, MouseButton::Left, criar, cx)?;
            assentar(janela, cx)
        })?;
        fotografar("apagar-pasta", &|janela, cx| {
            abrir_menu_da_mae(janela, cx)?;
            let apagar = linha_do_menu(PASTA_MAE_NA_BARRA, 3, 1.0);
            clicar(janela, MouseButton::Left, apagar, cx)?;
            assentar(janela, cx)
        })?;
        fotografar("adicionar", &|janela, cx| {
            clicar(janela, MouseButton::Right, PRIMEIRA_FOTO, cx)?;
            assentar(janela, cx)?;
            let adicionar = linha_do_menu(PRIMEIRA_FOTO, 0, 0.0);
            clicar(janela, MouseButton::Left, adicionar, cx)?;
            assentar(janela, cx)
        })?;
    }
    Ok(())
}

fn com_amostra(provisoria: &Path) -> Resultado<()> {
    let endereco = Endereco::provisorio(provisoria);
    if endereco.achar().is_none() {
        let autor = Autor::terminal(APP);
        criar_amostra(&endereco.criar()?, autor, ITENS_DA_AMOSTRA, &|_, _| {})?;
    }
    Ok(())
}

fn main() -> Resultado<()> {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let argumentos: Vec<&str> = argumentos.iter().map(String::as_str).collect();
    let provisoria = tempfile::tempdir()?;
    match argumentos.as_slice() {
        [saida] => fotografar(provisoria.path(), saida),
        [saida, "--vazia"] => {
            Endereco::provisorio(provisoria.path()).criar()?;
            fotografar(provisoria.path(), saida)
        }
        [saida, "--amostra", amostra] => {
            com_amostra(amostra.as_ref())?;
            fotografar(amostra.as_ref(), saida)
        }
        [saida, "--amostra", amostra, "importar"] => {
            com_amostra(amostra.as_ref())?;
            fotografar_importacao(amostra.as_ref(), saida)
        }
        [saida, "--amostra", amostra, "de-fora"] => {
            com_amostra(amostra.as_ref())?;
            fotografar_de_fora(amostra.as_ref(), saida)
        }
        [saida, "--amostra", amostra, "lixeira"] => {
            com_amostra(amostra.as_ref())?;
            fotografar_lixeira(amostra.as_ref(), saida)
        }
        [saida, "--amostra", amostra, "pastas"] => {
            com_amostra(amostra.as_ref())?;
            fotografar_pastas(amostra.as_ref(), saida)
        }
        [saida, "--amostra", amostra, "colar"] => {
            com_amostra(amostra.as_ref())?;
            fotografar_colagem(amostra.as_ref(), saida)
        }
        [saida, fotos] => {
            guardar_fotos(fotos.as_ref(), provisoria.path())?;
            fotografar(provisoria.path(), saida)
        }
        _ => Err(
            "use: foto SAIDA [FOTOS | --vazia | --amostra PASTA [importar | de-fora | lixeira | pastas | colar]]"
                .into(),
        ),
    }
}
