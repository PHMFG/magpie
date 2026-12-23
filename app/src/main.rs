use std::path::PathBuf;
use std::process::ExitCode;

use gpui::QuitMode;
use magpie::{APP, Endereco, Vigilia, abrir};
use rookery::report::{Identidade, instalar, pasta_do_usuario};

const VARIAVEL_DA_BIBLIOTECA: &str = "ROOKERY_LIBRARY";

fn main() -> ExitCode {
    if let Some(pasta) = pasta_do_usuario() {
        let versao = env!("CARGO_PKG_VERSION").into();
        instalar(
            Identidade {
                app: APP.into(),
                versao,
            },
            pasta,
        );
    }
    let Some(endereco) = biblioteca_pedida().and_then(Endereco::do_usuario) else {
        eprintln!("use: {APP} [--library PASTA]");
        return ExitCode::FAILURE;
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| abrir(endereco, Vigilia::Ligada, cx));
    ExitCode::SUCCESS
}

fn biblioteca_pedida() -> Option<Option<PathBuf>> {
    let mut argumentos = std::env::args_os().skip(1);
    let escrita = match argumentos.next() {
        None => std::env::var_os(VARIAVEL_DA_BIBLIOTECA),
        Some(opcao) if opcao == "--library" => Some(argumentos.next()?),
        Some(_) => return None,
    };
    match escrita {
        None => Some(None),
        Some(pasta) => std::path::absolute(pasta).ok().map(Some),
    }
}
