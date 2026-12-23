use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use magpie::{APP, Endereco, Vigilia, abrir};
use rookery::store::{Autor, Biblioteca, ItemId};
use serde_json::Value;
use tempfile::TempDir;

const LIMITE: Duration = Duration::from_secs(10);
const MAIS_PARADAS: usize = 40;

pub struct Acervo {
    lugar: TempDir,
}

impl Acervo {
    pub fn vazio() -> Self {
        Self {
            lugar: tempfile::tempdir().expect("a pasta temporária aceita escrita"),
        }
    }

    pub fn com_fotos(nomes: &[&str]) -> (Self, Vec<ItemId>) {
        let acervo = Self::vazio();
        acervo.endereco().criar().expect("a pasta é nova");
        let itens = nomes
            .iter()
            .map(|nome| acervo.guardar(&acervo.foto(nome)))
            .collect();
        (acervo, itens)
    }

    pub fn endereco(&self) -> Endereco {
        Endereco::provisorio(self.lugar.path())
    }

    pub fn pasta(&self) -> &Path {
        self.lugar.path()
    }

    pub fn biblioteca(&self) -> Biblioteca {
        let pasta = self.endereco().achar().expect("a biblioteca foi criada");
        Biblioteca::abrir(pasta, Autor::terminal(APP)).expect("a biblioteca abre")
    }

    pub fn guardar(&self, arquivo: &Path) -> ItemId {
        self.biblioteca()
            .guardar(arquivo)
            .expect("o arquivo é guardado")
            .item()
    }

    fn foto(&self, nome: &str) -> PathBuf {
        let tom = nome.bytes().fold(0_u8, u8::wrapping_add);
        let caminho = self.lugar.path().join(format!("{nome}.png"));
        RgbImage::from_pixel(64, 48, Rgb([tom, 95, 138]))
            .save(&caminho)
            .expect("a pasta temporária aceita escrita");
        caminho
    }

    pub fn abrir(&self, cx: &mut TestAppContext) -> Prova {
        cx.executor().allow_parking();
        cx.update(|cx| abrir(self.endereco(), Vigilia::Desligada, cx));
        Prova::nova(cx)
    }
}

pub struct Prova {
    pub cx: VisualTestContext,
}

impl Prova {
    fn nova(cx: &mut TestAppContext) -> Self {
        cx.run_until_parked();
        let mut cx = VisualTestContext::from_window(cx.windows()[0], cx);
        cx.update(|janela, _| janela.activate_window());
        cx.simulate_accessibility_activation();
        Self { cx }
    }

    fn arvore(&mut self) -> Value {
        self.cx.run_until_parked();
        let escrita = self
            .cx
            .update(|janela, _| janela.debug_a11y_tree_json())
            .expect("o leitor de tela está ligado");
        serde_json::from_str(&escrita).expect("a GPUI escreve JSON")
    }

    pub fn nomes(&mut self, papel: &str) -> Vec<String> {
        self.arvore()["nodes"]
            .as_object()
            .into_iter()
            .flat_map(|nos| nos.values())
            .map(|no| &no["aria"])
            .filter(|aria| aria["role"] == papel)
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    pub fn itens(&mut self) -> Vec<String> {
        let mut nomes = self.nomes("ListBoxOption");
        nomes.sort();
        nomes
    }

    pub fn escolhidos(&mut self) -> Vec<String> {
        self.arvore()["nodes"]
            .as_object()
            .into_iter()
            .flat_map(|nos| nos.values())
            .map(|no| &no["aria"])
            .filter(|aria| aria["role"] == "ListBoxOption" && aria["selected"] == true)
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    pub fn em_foco(&mut self) -> Option<String> {
        let arvore = self.arvore();
        let foco = arvore["gpui_focus"].as_str()?;
        let nome = arvore["nodes"][foco]["aria"]["label"].as_str()?;
        Some(nome.to_owned())
    }

    pub fn ir_ate(&mut self, nome: &str) {
        let mut paradas = 0;
        while self.em_foco().as_deref() != Some(nome) {
            paradas += 1;
            assert!(paradas < MAIS_PARADAS, "o Tab não chegou em {nome}");
            self.teclar("tab");
        }
    }

    pub fn acionar(&mut self, nome: &str) {
        self.ir_ate(nome);
        self.teclar("enter");
    }

    pub fn teclar(&mut self, tecla: &'static str) {
        self.cx.simulate_keystrokes(tecla);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(tecla).expect("a tecla existe"),
        });
    }

    pub fn esperar(&mut self, o_que: &str, pronto: impl Fn(&mut Self) -> bool) {
        let fim = Instant::now() + LIMITE;
        while !pronto(self) {
            assert!(Instant::now() < fim, "demorou: {o_que}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.update(|janela, _| janela.refresh());
        }
    }

    pub fn esperar_itens(&mut self, nomes: &[&str]) {
        self.esperar(&format!("{nomes:?}"), |prova| prova.itens() == nomes);
    }

    pub fn esperar_texto(&mut self, papel: &str, nome: &str) {
        self.esperar(nome, |prova| {
            prova.nomes(papel).iter().any(|escrito| escrito == nome)
        });
    }
}
