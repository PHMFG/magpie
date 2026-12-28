use std::path::PathBuf;
use std::process::ExitCode;

use gpui::QuitMode;
use magpie::{APP, Location, Watch, open};
use rookery::report::{AppIdentity, install, user_folder};

const LIBRARY_VARIABLE: &str = "ROOKERY_LIBRARY";

fn main() -> ExitCode {
    if let Some(folder) = user_folder() {
        let version = env!("CARGO_PKG_VERSION").into();
        install(
            AppIdentity {
                app: APP.into(),
                version,
            },
            folder,
        );
    }
    let Some(location) = requested_library().and_then(Location::for_user) else {
        eprintln!("usage: {APP} [--library FOLDER]");
        return ExitCode::FAILURE;
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(location, Watch::On, cx));
    ExitCode::SUCCESS
}

fn requested_library() -> Option<Option<PathBuf>> {
    let mut arguments = std::env::args_os().skip(1);
    let written = match arguments.next() {
        None => std::env::var_os(LIBRARY_VARIABLE),
        Some(option) if option == "--library" => Some(arguments.next()?),
        Some(_) => return None,
    };
    match written {
        None => Some(None),
        Some(folder) => std::path::absolute(folder).ok().map(Some),
    }
}
