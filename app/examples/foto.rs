use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use magpie::{APP, Endereco, Vigilia, preparar, raiz};
use rookery::cli::criar_amostra;
use rookery::store::{Autor, Biblioteca, ItemId};
use rookery::tokens::Modo;
use rookery::ui::{Movimento, trocar_modo, trocar_movimento};

const VOLTAS: usize = 60;
const ESPERA: Duration = Duration::from_millis(5);
const PASSO: Duration = Duration::from_millis(100);
const ITENS_DA_AMOSTRA: usize = 2_481;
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

fn fotografar(provisoria: &Path, saida: &str) -> Resultado<()> {
    let letras = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(letras, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| preparar(Modo::Claro, cx))?;
    cx.update(|cx| trocar_movimento(cx, Movimento::Reduzido));
    for (tamanho, largura, altura) in JANELAS {
        let endereco = Endereco::provisorio(provisoria);
        let janela = cx
            .open_window(size(px(largura), px(altura)), |janela, cx| {
                raiz(endereco, Vigilia::Desligada, janela, cx)
            })?
            .into();
        for (modo, nome) in [(Modo::Claro, "claro"), (Modo::Escuro, "escuro")] {
            cx.update(|cx| trocar_modo(cx, modo));
            assentar(janela, &mut cx)?;
            cx.capture_screenshot(janela)?
                .save(format!("{saida}-{tamanho}-{nome}.png"))?;
        }
    }
    Ok(())
}

fn main() -> Resultado<()> {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let provisoria = tempfile::tempdir()?;
    match argumentos.as_slice() {
        [saida] => fotografar(provisoria.path(), saida),
        [saida, opcao] if opcao == "--amostra" => {
            let biblioteca = Endereco::provisorio(provisoria.path()).criar()?;
            criar_amostra(
                &biblioteca,
                Autor::terminal(APP),
                ITENS_DA_AMOSTRA,
                &|_, _| {},
            )?;
            fotografar(provisoria.path(), saida)
        }
        [saida, fotos] => {
            guardar_fotos(fotos.as_ref(), provisoria.path())?;
            fotografar(provisoria.path(), saida)
        }
        _ => Err("use: foto SAIDA [FOTOS | --amostra]".into()),
    }
}
