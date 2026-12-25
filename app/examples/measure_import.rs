use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, ExternalPaths, FileDropEvent, Modifiers,
    MouseButton, MouseUpEvent, Pixels, PlatformInput, Point, QuitMode, WindowOptions,
    WindowingRequest, point, px,
};
use magpie::{Location, Watch, prepare, root};
use rookery::store::{Query, Reader};
use rookery::tokens::ColorMode;

const FRAME: Duration = Duration::from_millis(16);
const BETWEEN_COUNTS: Duration = Duration::from_millis(100);
const TIMEOUT: Duration = Duration::from_secs(90);
const WARM_UP: Duration = Duration::from_secs(1);
const PANEL_CENTER: Point<Pixels> = point(px(600.0), px(400.0));

type Outcome<T> = Result<T, Box<dyn Error>>;

fn count(library: &Path) -> usize {
    Reader::open(library)
        .and_then(|reader| reader.count(&Query::default()))
        .unwrap_or_default()
}

fn drop_files(window: AnyWindowHandle, files: &[PathBuf], cx: &mut App) -> gpui::Result<()> {
    let events = [
        PlatformInput::FileDrop(FileDropEvent::Entered {
            position: PANEL_CENTER,
            paths: ExternalPaths(files.iter().cloned().collect()),
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: PANEL_CENTER,
            modifiers: Modifiers::default(),
            click_count: 1,
        }),
    ];
    for event in events {
        window.update(cx, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(event, cx);
        })?;
    }
    Ok(())
}

async fn longest_stall(
    window: AnyWindowHandle,
    duration: Duration,
    until: impl Fn() -> bool,
    cx: &mut AsyncApp,
) -> gpui::Result<Duration> {
    let start = Instant::now();
    let mut previous = start;
    let mut longest = Duration::ZERO;
    while !until() && start.elapsed() < duration {
        cx.background_executor().timer(FRAME).await;
        cx.update_window(window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })?;
        let now = Instant::now();
        longest = longest.max(now - previous);
        previous = now;
    }
    Ok(longest)
}

async fn measure(
    window: AnyWindowHandle,
    library: Arc<Path>,
    files: Vec<PathBuf>,
    cx: &mut AsyncApp,
) -> gpui::Result<()> {
    longest_stall(window, WARM_UP, || false, cx).await?;
    let idle = longest_stall(window, WARM_UP, || false, cx).await?;
    println!(
        "maior intervalo entre quadros, parado: {:.1} ms",
        in_ms(idle)
    );
    let before = count(&library);
    let expected = before + files.len();
    let start = Instant::now();
    cx.update(|cx| drop_files(window, &files, cx))?;
    let count = cx.background_executor().spawn({
        let clock = cx.background_executor().clone();
        async move {
            while count(&library) < expected {
                clock.timer(BETWEEN_COUNTS).await;
            }
            start.elapsed()
        }
    });
    let longest = longest_stall(window, TIMEOUT, || count.is_ready(), cx).await?;
    println!(
        "maior intervalo entre quadros, guardando: {:.1} ms",
        in_ms(longest)
    );
    println!(
        "{} arquivos em {:.1} s",
        files.len(),
        count.await.as_secs_f64()
    );
    Ok(())
}

fn in_ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn main() -> Outcome<()> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [folder, photos] = arguments.as_slice() else {
        return Err("use: medir_importacao PASTA FOTOS".into());
    };
    let location = Location::temporary(folder);
    let library: Arc<Path> = match location.known_path() {
        Some(existing) => existing.into(),
        None => location.create()?.into(),
    };
    let files = std::fs::read_dir(photos)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Outcome<Vec<PathBuf>>>()?;
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_windowing(WindowingRequest::Headless)
        .run(move |cx| {
            prepare(ColorMode::Light, cx).expect("as fontes vêm no pacote");
            let options = WindowOptions {
                show: false,
                focus: false,
                ..WindowOptions::default()
            };
            let opening =
                cx.open_window(options, |window, cx| root(location, Watch::On, window, cx));
            cx.spawn(async move |cx| {
                let measurement = match opening.await {
                    Ok(window) => measure(window.into(), library, files, cx).await,
                    Err(error) => Err(error),
                };
                if let Err(error) = measurement {
                    eprintln!("{error}");
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    Ok(())
}
