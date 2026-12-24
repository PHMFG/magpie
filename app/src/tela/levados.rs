use std::collections::HashSet;
use std::sync::Arc;

use gpui::App;
use rookery::cli::contar;
use rookery::store::{Biblioteca, Erro, ItemId, Ordem};

use super::{Situacao, Tela};

#[derive(Clone)]
pub struct Levados {
    pub ordens: HashSet<Ordem>,
    pub itens: Arc<[ItemId]>,
}

impl Levados {
    pub fn achar(biblioteca: &Biblioteca, ordens: HashSet<Ordem>) -> Result<Self, Erro> {
        let leitor = biblioteca.leitor()?;
        let itens = ordens
            .iter()
            .map(|ordem| leitor.identificador(*ordem))
            .collect::<Result<_, Erro>>()?;
        Ok(Self { ordens, itens })
    }

    pub fn contados(&self) -> String {
        contar(self.itens.len(), "item", "itens")
    }
}

impl Tela {
    pub(super) fn escolhidos(&self, cx: &App) -> HashSet<Ordem> {
        match &self.situacao {
            Situacao::Aberta(retrato) => retrato.lista.escolhidos(self.mosaico.read(cx).selecao()),
            _ => HashSet::new(),
        }
    }
}
