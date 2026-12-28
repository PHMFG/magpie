use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use magpie::{APP, Location, Watch, prepare, root};
use rookery::cli::create_sample;
use rookery::store::{Author, Query, Reader, Rule};
use rookery::tokens::ColorMode;
use rookery::ui::{Motion, set_motion};

const PAUSE: Duration = Duration::from_millis(1);
const STEP: Duration = Duration::from_millis(16);
const WIDTH: u32 = 1440;
const FIRST_PHOTO_CENTER: (u32, u32) = (290, 110);

type Outcome<T> = Result<T, Box<dyn Error>>;

fn timed<T>(name: &str, action: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let done = action();
    println!("{name}: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    done
}

fn measure_reads(folder: &PathBuf) -> Outcome<()> {
    let reader = timed("open the reader", || Reader::open(folder))?;
    let all = Query::default();
    let unfiled = Query::default().with(Rule::Unfiled);
    let untagged = Query::default().with(Rule::Untagged);
    timed("count everything", || reader.count(&all))?;
    timed("count without a folder", || reader.count(&unfiled))?;
    timed("count without a tag", || reader.count(&untagged))?;
    let folders = timed("list folders", || reader.folders())?;
    timed("count each folder", || {
        folders.iter().try_for_each(|folder| {
            reader
                .count(&Query::default().with(Rule::Folder(folder.id)))
                .map(|_| ())
        })
    })?;
    println!("folders: {}", folders.len());
    timed("summary", || reader.summary())?;
    let entries = timed("find everything", || reader.find(&all))?;
    println!("items: {}", entries.len());
    Ok(())
}

fn is_first_photo_visible(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Outcome<bool> {
    let screen = cx.capture_screenshot(window)?;
    let (x, y) = FIRST_PHOTO_CENTER;
    let scale = screen.width() / WIDTH;
    let offsets = [(0, 0), (20, 0), (0, 20), (20, 20)];
    let colors: HashSet<_> = offsets
        .into_iter()
        .map(|(dx, dy)| *screen.get_pixel((x + dx) * scale, (y + dy) * scale))
        .collect();
    Ok(colors.len() > 1)
}

fn measure_opening(location: Location) -> Outcome<()> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| prepare(ColorMode::Light, cx))?;
    cx.update(|cx| set_motion(cx, Motion::Reduced));
    let start = Instant::now();
    let window: AnyWindowHandle = cx
        .open_window(size(px(1440.0), px(900.0)), |window, cx| {
            root(location, Watch::Off, window, cx)
        })?
        .into();
    while !is_first_photo_visible(window, &mut cx)? {
        cx.run_until_parked();
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
        std::thread::sleep(PAUSE);
    }
    println!(
        "open until the first photo shows: {:.0} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

fn main() -> Outcome<()> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [folder, items] = arguments.as_slice() else {
        return Err("usage: measure FOLDER ITEMS".into());
    };
    let location = Location::temporary(folder);
    if location.known_path().is_none() {
        let created = location.create()?;
        let items = items.to_string_lossy().parse()?;
        timed("create the sample", || {
            create_sample(&created, Author::terminal(APP), items, &|_, _| {})
        })?;
    }
    let library = location.known_path().ok_or("the library was created")?;
    measure_reads(&library)?;
    measure_opening(location)
}
