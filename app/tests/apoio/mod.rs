use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{
    ExternalPaths, FileDropEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels,
    PlatformInput, Point, TestAppContext, VisualTestContext,
};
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

    pub fn usar_em(&self, pagina: &str, itens: &[ItemId]) {
        let pasta = self.endereco().achar().expect("a biblioteca foi criada");
        Biblioteca::abrir(pasta, Autor::tela("caderno"))
            .and_then(|mut caderno| caderno.dizer_usos(pagina, itens))
            .expect("o outro app avisa o uso");
    }

    pub fn guardar(&self, arquivo: &Path) -> ItemId {
        self.biblioteca()
            .guardar(arquivo)
            .expect("o arquivo é guardado")
            .item()
    }

    pub fn perder_o_banco(&self) {
        let pasta = self.endereco().achar().expect("a biblioteca foi criada");
        for nome in ["rookery.db", "rookery.db-shm", "rookery.db-wal"] {
            let _nem_todo_banco_tem_diario = std::fs::remove_file(pasta.join(nome));
        }
    }

    pub fn foto(&self, nome: &str) -> PathBuf {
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

fn nomes_na(arvore: &Value, papel: &str) -> Vec<String> {
    campo_na(arvore, papel, "label")
}

fn campo_na(arvore: &Value, papel: &str, campo: &str) -> Vec<String> {
    arvore["nodes"]
        .as_object()
        .into_iter()
        .flat_map(|nos| nos.values())
        .map(|no| &no["aria"])
        .filter(|aria| aria["role"] == papel)
        .filter_map(|aria| aria[campo].as_str().map(str::to_owned))
        .collect()
}

fn em_destaque_na(arvore: &Value) -> Option<String> {
    let destaque = arvore["active_descendant_focus"].as_str()?;
    let nome = arvore["nodes"][destaque]["aria"]["label"].as_str()?;
    Some(nome.to_owned())
}

fn foco_na(arvore: &Value) -> Option<String> {
    let foco = arvore["gpui_focus"].as_str()?;
    let nome = arvore["nodes"][foco]["aria"]["label"].as_str()?;
    Some(nome.to_owned())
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
        self.arvore_agora()
    }

    fn arvore_agora(&mut self) -> Value {
        let escrita = self
            .cx
            .update(|janela, _| janela.debug_a11y_tree_json())
            .expect("o leitor de tela está ligado");
        serde_json::from_str(&escrita).expect("a GPUI escreve JSON")
    }

    pub fn nomes(&mut self, papel: &str) -> Vec<String> {
        nomes_na(&self.arvore(), papel)
    }

    pub fn textos(&mut self) -> Vec<String> {
        campo_na(&self.arvore(), "Label", "value")
    }

    pub fn valor(&mut self, papel: &str, nome: &str) -> Option<String> {
        self.arvore()["nodes"]
            .as_object()?
            .values()
            .map(|no| &no["aria"])
            .find(|aria| aria["role"] == papel && aria["label"] == nome)
            .and_then(|aria| aria["value"].as_str().map(str::to_owned))
    }

    pub fn descricoes(&mut self, papel: &str) -> Vec<String> {
        campo_na(&self.arvore(), papel, "description")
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
        foco_na(&self.arvore())
    }

    pub fn andar_ate(&mut self, papel: &str, nome: &str) {
        while !nomes_na(&self.arvore_agora(), papel).contains(&nome.to_owned()) {
            assert!(self.cx.executor().tick(), "nada mais anda antes de {nome}");
        }
    }

    pub fn ir_ate_sem_andar(&mut self, nome: &str) {
        let mut paradas = 0;
        while foco_na(&self.arvore_agora()).as_deref() != Some(nome) {
            paradas += 1;
            assert!(paradas < MAIS_PARADAS, "o Tab não chegou em {nome}");
            self.teclar_sem_andar("tab");
        }
    }

    pub fn teclar_sem_andar(&mut self, tecla: &'static str) {
        let tecla = Keystroke::parse(tecla).expect("a tecla existe");
        self.cx.update(|janela, cx| {
            janela.dispatch_keystroke(tecla.clone(), cx);
            let solta = PlatformInput::KeyUp(KeyUpEvent { keystroke: tecla });
            janela.dispatch_event(solta, cx);
        });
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

    pub fn acionar_no_dialogo(&mut self, nome: &str) {
        self.ir_ate("Cancelar");
        self.teclar("tab");
        assert_eq!(self.em_foco().as_deref(), Some(nome));
        self.teclar("enter");
    }

    pub fn escolher_no_menu(&mut self, nome: &str) {
        self.ir_no_menu_ate(nome);
        self.teclar("enter");
    }

    pub fn ir_no_menu_ate(&mut self, nome: &str) {
        self.esperar_texto("MenuItem", nome);
        self.teclar("home");
        let mut paradas = 0;
        while em_destaque_na(&self.arvore()).as_deref() != Some(nome) {
            paradas += 1;
            assert!(paradas < MAIS_PARADAS, "as setas não chegaram em {nome}");
            self.teclar("down");
        }
    }

    pub fn responder_escolha(&mut self, caminhos: Option<Vec<PathBuf>>) {
        self.cx.simulate_path_prompt_response(|_| caminhos);
        self.cx.run_until_parked();
    }

    pub fn clicar(&mut self, botao: MouseButton, onde: Point<Pixels>) {
        let nenhum = Modifiers::default();
        self.cx.simulate_mouse_move(onde, None, nenhum);
        self.cx.simulate_mouse_down(onde, botao, nenhum);
        self.cx.simulate_mouse_up(onde, botao, nenhum);
    }

    pub fn apertar(&mut self, onde: Point<Pixels>) {
        let nenhum = Modifiers::default();
        self.cx.simulate_mouse_move(onde, None, nenhum);
        self.cx.simulate_mouse_down(onde, MouseButton::Left, nenhum);
    }

    pub fn arrastar_ate(&mut self, onde: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(onde, MouseButton::Left, Modifiers::default());
        self.cx.update(|janela, _| janela.refresh());
        self.cx.run_until_parked();
    }

    pub fn largar(&mut self, onde: Point<Pixels>) {
        self.largar_com(onde, Modifiers::default());
    }

    pub fn largar_com(&mut self, onde: Point<Pixels>, modificadores: Modifiers) {
        self.cx
            .simulate_mouse_up(onde, MouseButton::Left, modificadores);
    }

    pub fn soltar(&mut self, onde: Point<Pixels>, caminhos: &[PathBuf]) {
        self.passar_com_arquivos(onde, caminhos);
        self.cx
            .simulate_event(FileDropEvent::Submit { position: onde });
    }

    pub fn passar_com_arquivos(&mut self, onde: Point<Pixels>, caminhos: &[PathBuf]) {
        self.cx.simulate_event(FileDropEvent::Entered {
            position: onde,
            paths: ExternalPaths(caminhos.iter().cloned().collect()),
        });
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
