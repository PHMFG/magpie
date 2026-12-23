use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};

use rookery::store::{Acao, Erro, Ficha, ItemId, Leitor, Ordem};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rotulo {
    pub nome: String,
    pub formato: String,
}

impl Rotulo {
    fn da_ficha(ficha: &Ficha) -> Self {
        Self {
            nome: sem_extensao(&ficha.nome, &ficha.formato).to_owned(),
            formato: ficha.formato.to_uppercase(),
        }
    }
}

#[derive(Default)]
pub struct Nomes {
    conhecidos: RwLock<HashMap<Ordem, Rotulo>>,
    visto: AtomicU64,
}

impl Nomes {
    pub fn rotulo(&self, ordem: Ordem) -> Option<Rotulo> {
        let conhecidos = self
            .conhecidos
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        conhecidos.get(&ordem).cloned()
    }

    pub fn conhecer(&self, leitor: &Leitor, ordem: Ordem) -> Result<(), Erro> {
        if self.rotulo(ordem).is_some() {
            return Ok(());
        }
        self.anotar(&leitor.ficha(leitor.identificador(ordem)?)?);
        Ok(())
    }

    pub fn por_em_dia(&self, leitor: &Leitor) -> Result<u64, Erro> {
        let agora = leitor.ultima_mudanca()?;
        let antes = self.visto.swap(agora, Ordering::AcqRel);
        if antes == agora || self.nenhum() {
            return Ok(agora);
        }
        let mudancas = leitor.mudancas_desde(antes)?;
        if mudancas
            .iter()
            .any(|mudanca| mudanca.acao == Acao::Restaurou)
        {
            self.reler_todos(leitor)?;
            return Ok(agora);
        }
        let mudados: HashSet<ItemId> = mudancas.iter().filter_map(|mudanca| mudanca.item).collect();
        for item in mudados {
            match leitor.ficha(item) {
                Ok(ficha) if self.rotulo(ficha.ordem).is_some() => self.anotar(&ficha),
                Ok(_) | Err(Erro::ItemInexistente) => {}
                Err(erro) => return Err(erro),
            }
        }
        Ok(agora)
    }

    fn nenhum(&self) -> bool {
        self.conhecidos
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    fn anotar(&self, ficha: &Ficha) {
        self.conhecidos
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(ficha.ordem, Rotulo::da_ficha(ficha));
    }

    fn reler_todos(&self, leitor: &Leitor) -> Result<(), Erro> {
        let antigos = std::mem::take(
            &mut *self
                .conhecidos
                .write()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for ordem in antigos.into_keys() {
            match self.conhecer(leitor, ordem) {
                Ok(()) | Err(Erro::ItemInexistente) => {}
                Err(erro) => return Err(erro),
            }
        }
        Ok(())
    }
}

fn sem_extensao<'a>(nome: &'a str, formato: &str) -> &'a str {
    match nome.rsplit_once('.') {
        Some((antes, extensao)) if !antes.is_empty() && extensao.eq_ignore_ascii_case(formato) => {
            antes
        }
        _ => nome,
    }
}

#[cfg(test)]
mod testes {
    use super::sem_extensao;

    #[test]
    fn so_a_extensao_do_formato_sai_do_nome() {
        assert_eq!(sem_extensao("gato.PNG", "png"), "gato");
        assert_eq!(sem_extensao("relatório v1.2", "pdf"), "relatório v1.2");
        assert_eq!(sem_extensao(".png", "png"), ".png");
        assert_eq!(sem_extensao("foto.final.jpg", "jpg"), "foto.final");
    }
}
