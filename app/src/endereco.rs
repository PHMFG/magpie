use std::path::{Path, PathBuf};

use rookery::store::{Ajustes, Autor, Biblioteca, Erro};

pub const APP: &str = "magpie";
const BIBLIOTECA_NOVA: &str = "Pictures/Biblioteca by ph";

pub struct Endereco {
    pedido: Option<PathBuf>,
    ajustes: Ajustes,
    pasta_nova: PathBuf,
}

impl Endereco {
    pub fn do_usuario(pedido: Option<PathBuf>) -> Option<Self> {
        Some(Self {
            pedido,
            ajustes: Ajustes::do_usuario()?,
            pasta_nova: std::env::home_dir()?.join(BIBLIOTECA_NOVA),
        })
    }

    pub fn provisorio(pasta: &Path) -> Self {
        Self {
            pedido: None,
            ajustes: Ajustes::em(pasta.join("ajustes")),
            pasta_nova: pasta.join("biblioteca"),
        }
    }

    pub fn achar(&self) -> Option<PathBuf> {
        self.pedido
            .clone()
            .or_else(|| self.ajustes.biblioteca().map(|lembrada| lembrada.caminho))
    }

    pub fn abrir(&self) -> Result<Option<PathBuf>, Erro> {
        self.achar()
            .map(|pasta| Ok(Biblioteca::abrir(pasta, autor())?.pasta().to_owned()))
            .transpose()
    }

    pub fn criar(&self) -> Result<PathBuf, Erro> {
        self.lembrar(&Biblioteca::abrir_ou_criar(&self.pasta_nova, autor())?)
    }

    pub fn trocar(&self, pasta: &Path) -> Result<PathBuf, Erro> {
        self.lembrar(&Biblioteca::abrir(pasta, autor())?)
    }

    fn lembrar(&self, biblioteca: &Biblioteca) -> Result<PathBuf, Erro> {
        self.ajustes.lembrar(biblioteca.id(), biblioteca.pasta())?;
        Ok(biblioteca.pasta().to_owned())
    }
}

pub fn autor() -> Autor {
    Autor::tela(APP)
}

#[cfg(test)]
mod testes {
    use super::Endereco;

    #[test]
    fn sem_biblioteca_nenhuma_nada_e_criado() {
        let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let endereco = Endereco::provisorio(pasta.path());
        assert!(matches!(endereco.abrir(), Ok(None)));
        assert!(!endereco.pasta_nova.exists());
    }

    #[test]
    fn a_biblioteca_criada_e_lembrada() {
        let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let criada = Endereco::provisorio(pasta.path())
            .criar()
            .expect("a pasta é nova");
        let de_novo = Endereco::provisorio(pasta.path())
            .abrir()
            .expect("ela abre")
            .expect("ela foi lembrada");
        assert_eq!(de_novo.canonicalize().ok(), criada.canonicalize().ok());
    }

    #[test]
    fn a_biblioteca_que_sumiu_nao_e_recriada() {
        let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let endereco = Endereco::provisorio(pasta.path());
        let criada = endereco.criar().expect("a pasta é nova");
        std::fs::rename(&criada, pasta.path().join("outro lugar")).expect("a pasta muda de nome");
        assert!(endereco.abrir().is_err());
        assert!(!criada.exists());
    }
}
