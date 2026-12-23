use std::collections::HashSet;
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use magpie::{APP, Endereco, Vigilia, preparar, raiz};
use rookery::cli::criar_amostra;
use rookery::store::{Autor, Consulta, Leitor, Regra};
use rookery::tokens::Modo;
use rookery::ui::{Movimento, trocar_movimento};

const ESPERA: Duration = Duration::from_millis(1);
const PASSO: Duration = Duration::from_millis(16);
const LARGURA: u32 = 1440;
const MEIO_DA_PRIMEIRA_FOTO: (u32, u32) = (290, 110);

type Resultado<T> = Result<T, Box<dyn Error>>;

fn cronometrar<T>(nome: &str, fazer: impl FnOnce() -> T) -> T {
    let inicio = Instant::now();
    let feito = fazer();
    println!("{nome}: {:.1} ms", inicio.elapsed().as_secs_f64() * 1000.0);
    feito
}

fn medir_leituras(pasta: &PathBuf) -> Resultado<()> {
    let leitor = cronometrar("abrir o leitor", || Leitor::abrir(pasta))?;
    let tudo = Consulta::default();
    let sem_pasta = Consulta::default().com(Regra::SemPasta);
    let sem_etiqueta = Consulta::default().com(Regra::SemEtiqueta);
    cronometrar("contar tudo", || leitor.contar(&tudo))?;
    cronometrar("contar sem pasta", || leitor.contar(&sem_pasta))?;
    cronometrar("contar sem etiqueta", || leitor.contar(&sem_etiqueta))?;
    let pastas = cronometrar("listar pastas", || leitor.pastas())?;
    cronometrar("contar cada pasta", || {
        pastas.iter().try_for_each(|pasta| {
            leitor
                .contar(&Consulta::default().com(Regra::Pasta(pasta.id)))
                .map(|_| ())
        })
    })?;
    println!("pastas: {}", pastas.len());
    cronometrar("resumo", || leitor.resumo())?;
    let entradas = cronometrar("procurar tudo", || leitor.procurar(&tudo))?;
    println!("itens: {}", entradas.len());
    Ok(())
}

fn primeira_foto_apareceu(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Resultado<bool> {
    let tela = cx.capture_screenshot(janela)?;
    let (x, y) = MEIO_DA_PRIMEIRA_FOTO;
    let escala = tela.width() / LARGURA;
    let vizinhos = [(0, 0), (20, 0), (0, 20), (20, 20)];
    let cores: HashSet<_> = vizinhos
        .into_iter()
        .map(|(dx, dy)| *tela.get_pixel((x + dx) * escala, (y + dy) * escala))
        .collect();
    Ok(cores.len() > 1)
}

fn medir_abertura(endereco: Endereco) -> Resultado<()> {
    let letras = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(letras, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| preparar(Modo::Claro, cx))?;
    cx.update(|cx| trocar_movimento(cx, Movimento::Reduzido));
    let inicio = Instant::now();
    let janela: AnyWindowHandle = cx
        .open_window(size(px(1440.0), px(900.0)), |janela, cx| {
            raiz(endereco, Vigilia::Desligada, janela, cx)
        })?
        .into();
    while !primeira_foto_apareceu(janela, &mut cx)? {
        cx.run_until_parked();
        cx.advance_clock(PASSO);
        cx.update_window(janela, |_, janela, _| janela.refresh())?;
        std::thread::sleep(ESPERA);
    }
    println!(
        "abrir até ver a primeira foto: {:.0} ms",
        inicio.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

fn main() -> Resultado<()> {
    let argumentos: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [pasta, itens] = argumentos.as_slice() else {
        return Err("use: medir PASTA ITENS".into());
    };
    let endereco = Endereco::provisorio(pasta);
    if endereco.achar().is_none() {
        let criada = endereco.criar()?;
        let itens = itens.to_string_lossy().parse()?;
        cronometrar("criar a amostra", || {
            criar_amostra(&criada, Autor::terminal(APP), itens, &|_, _| {})
        })?;
    }
    let biblioteca = endereco.achar().ok_or("a biblioteca foi criada")?;
    medir_leituras(&biblioteca)?;
    medir_abertura(endereco)
}
