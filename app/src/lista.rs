use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use rookery::store::{Entrada, Leitor, Ordem};
use rookery::tokens::{Cor, neutro};
use rookery::ui::{Acervo, Quadro, Selecao};

use crate::nomes::{Nomes, Rotulo};

const QUADRO_SEM_IMAGEM: Quadro = Quadro {
    largura: 1.0,
    altura: 1.0,
    cor: neutro::N300,
};

pub struct Lista {
    entradas: Vec<Entrada>,
    nomes: Arc<Nomes>,
    leitor: Mutex<Leitor>,
}

impl Lista {
    pub fn nova(entradas: Vec<Entrada>, nomes: Arc<Nomes>, leitor: Leitor) -> Self {
        Self {
            entradas,
            nomes,
            leitor: Mutex::new(leitor),
        }
    }

    pub fn quantos(&self) -> usize {
        self.entradas.len()
    }

    pub fn escolhidos(&self, selecao: &Selecao) -> HashSet<Ordem> {
        selecao
            .indices()
            .filter_map(|onde| self.entradas.get(onde))
            .map(|entrada| entrada.ordem)
            .collect()
    }

    pub fn onde_estao(&self, itens: &HashSet<Ordem>) -> Selecao {
        let mut selecao = Selecao::nenhuma();
        if itens.is_empty() {
            return selecao;
        }
        for (onde, entrada) in self.entradas.iter().enumerate() {
            if itens.contains(&entrada.ordem) {
                selecao.juntar(onde..onde + 1);
            }
        }
        selecao
    }

    fn rotulo(&self, indice: usize) -> Rotulo {
        self.entradas
            .get(indice)
            .and_then(|entrada| self.nomes.rotulo(entrada.ordem))
            .unwrap_or_default()
    }
}

impl Acervo for Lista {
    fn total(&self) -> usize {
        self.entradas.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        match self.entradas.get(indice) {
            Some(entrada) if entrada.largura > 0 && entrada.altura > 0 => {
                let [vermelho, verde, azul] = entrada.cor;
                Quadro {
                    largura: f32::from(entrada.largura),
                    altura: f32::from(entrada.altura),
                    cor: Cor::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
                }
            }
            _ => QUADRO_SEM_IMAGEM,
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.entradas.get(indice)?.ordem;
        let leitor = self.leitor.lock().ok()?;
        self.nomes.conhecer(&leitor, ordem).ok()?;
        leitor.miniatura(ordem).ok()?
    }

    fn nome(&self, indice: usize) -> String {
        self.rotulo(indice).nome
    }

    fn formato(&self, indice: usize) -> String {
        self.rotulo(indice).formato
    }
}

pub struct Nenhuma;

impl Acervo for Nenhuma {
    fn total(&self) -> usize {
        0
    }

    fn quadro(&self, _: usize) -> Quadro {
        QUADRO_SEM_IMAGEM
    }

    fn miniatura(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}
