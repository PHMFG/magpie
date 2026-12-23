use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, ExternalPaths, FileDropEvent, Modifiers,
    MouseButton, MouseUpEvent, Pixels, PlatformInput, Point, QuitMode, WindowOptions,
    WindowingRequest, point, px,
};
use magpie::{Endereco, Vigilia, preparar, raiz};
use rookery::store::{Consulta, Leitor};
use rookery::tokens::Modo;

const QUADRO: Duration = Duration::from_millis(16);
const ENTRE_CONTAGENS: Duration = Duration::from_millis(100);
const LIMITE: Duration = Duration::from_secs(90);
const AQUECIMENTO: Duration = Duration::from_secs(1);
const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));

type Resultado<T> = Result<T, Box<dyn Error>>;

fn contar(biblioteca: &Path) -> usize {
    Leitor::abrir(biblioteca)
        .and_then(|leitor| leitor.contar(&Consulta::default()))
        .unwrap_or_default()
}

fn soltar(janela: AnyWindowHandle, arquivos: &[PathBuf], cx: &mut App) -> gpui::Result<()> {
    let eventos = [
        PlatformInput::FileDrop(FileDropEvent::Entered {
            position: MEIO_DO_PAINEL,
            paths: ExternalPaths(arquivos.iter().cloned().collect()),
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: MEIO_DO_PAINEL,
            modifiers: Modifiers::default(),
            click_count: 1,
        }),
    ];
    for evento in eventos {
        janela.update(cx, |_, janela, cx| {
            janela.draw(cx).clear(cx);
            janela.dispatch_event(evento, cx);
        })?;
    }
    Ok(())
}

async fn maior_travada(
    janela: AnyWindowHandle,
    durante: Duration,
    ate: impl Fn() -> bool,
    cx: &mut AsyncApp,
) -> gpui::Result<Duration> {
    let inicio = Instant::now();
    let mut anterior = inicio;
    let mut maior = Duration::ZERO;
    while !ate() && inicio.elapsed() < durante {
        cx.background_executor().timer(QUADRO).await;
        cx.update_window(janela, |_, janela, cx| {
            janela.refresh();
            janela.draw(cx).clear(cx);
        })?;
        let agora = Instant::now();
        maior = maior.max(agora - anterior);
        anterior = agora;
    }
    Ok(maior)
}

async fn medir(
    janela: AnyWindowHandle,
    biblioteca: Arc<Path>,
    arquivos: Vec<PathBuf>,
    cx: &mut AsyncApp,
) -> gpui::Result<()> {
    maior_travada(janela, AQUECIMENTO, || false, cx).await?;
    let parada = maior_travada(janela, AQUECIMENTO, || false, cx).await?;
    println!(
        "maior intervalo entre quadros, parado: {:.1} ms",
        em_ms(parada)
    );
    let antes = contar(&biblioteca);
    let esperados = antes + arquivos.len();
    let inicio = Instant::now();
    cx.update(|cx| soltar(janela, &arquivos, cx))?;
    let contagem = cx.background_executor().spawn({
        let relogio = cx.background_executor().clone();
        async move {
            while contar(&biblioteca) < esperados {
                relogio.timer(ENTRE_CONTAGENS).await;
            }
            inicio.elapsed()
        }
    });
    let maior = maior_travada(janela, LIMITE, || contagem.is_ready(), cx).await?;
    println!(
        "maior intervalo entre quadros, guardando: {:.1} ms",
        em_ms(maior)
    );
    println!(
        "{} arquivos em {:.1} s",
        arquivos.len(),
        contagem.await.as_secs_f64()
    );
    Ok(())
}

fn em_ms(tempo: Duration) -> f64 {
    tempo.as_secs_f64() * 1000.0
}

fn main() -> Resultado<()> {
    let argumentos: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [pasta, fotos] = argumentos.as_slice() else {
        return Err("use: medir_importacao PASTA FOTOS".into());
    };
    let endereco = Endereco::provisorio(pasta);
    let biblioteca: Arc<Path> = match endereco.achar() {
        Some(achada) => achada.into(),
        None => endereco.criar()?.into(),
    };
    let arquivos = std::fs::read_dir(fotos)?
        .map(|entrada| Ok(entrada?.path()))
        .collect::<Resultado<Vec<PathBuf>>>()?;
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_windowing(WindowingRequest::Headless)
        .run(move |cx| {
            preparar(Modo::Claro, cx).expect("as fontes vêm no pacote");
            let opcoes = WindowOptions {
                show: false,
                focus: false,
                ..WindowOptions::default()
            };
            let abertura = cx.open_window(opcoes, |janela, cx| {
                raiz(endereco, Vigilia::Ligada, janela, cx)
            });
            cx.spawn(async move |cx| {
                let medida = match abertura.await {
                    Ok(janela) => medir(janela.into(), biblioteca, arquivos, cx).await,
                    Err(erro) => Err(erro),
                };
                if let Err(erro) = medida {
                    eprintln!("{erro}");
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    Ok(())
}
