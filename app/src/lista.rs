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

    pub fn perdeu_so(&self, saindo: &HashSet<Ordem>, nova: &Self) -> bool {
        self.ordens()
            .filter(|ordem| !saindo.contains(ordem))
            .eq(nova.ordens())
    }

    fn ordens(&self) -> impl Iterator<Item = Ordem> {
        self.entradas.iter().map(|entrada| entrada.ordem)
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

#[cfg(test)]
mod testes {
    use std::collections::HashSet;
    use std::sync::Arc;

    use rookery::store::{Biblioteca, Consulta};

    use super::{Lista, Nomes};
    use crate::endereco::autor;

    #[test]
    fn perder_um_item_nao_e_o_mesmo_que_perder_outro() {
        let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let mut biblioteca = Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
            .expect("a pasta é nova");
        for nome in ["corvo", "gralha", "pega"] {
            let arquivo = lugar.path().join(nome);
            std::fs::write(&arquivo, nome).expect("a pasta temporária aceita escrita");
            biblioteca.guardar(&arquivo).expect("o arquivo é guardado");
        }
        let todos = biblioteca
            .leitor()
            .and_then(|leitor| leitor.procurar(&Consulta::default()))
            .expect("a biblioteca responde");
        let lista = |quais: &[usize]| {
            let entradas = quais.iter().map(|onde| todos[*onde]).collect();
            let leitor = biblioteca.leitor().expect("a biblioteca abre");
            Lista::nova(entradas, Arc::<Nomes>::default(), leitor)
        };
        let saindo = |quais: &[usize]| -> HashSet<_> {
            quais.iter().map(|onde| todos[*onde].ordem).collect()
        };
        let antes = lista(&[0, 1, 2]);
        assert!(antes.perdeu_so(&saindo(&[0]), &lista(&[1, 2])));
        assert!(!antes.perdeu_so(&saindo(&[0]), &lista(&[0, 2])));
        assert!(!antes.perdeu_so(&saindo(&[0, 1]), &lista(&[1, 2])));
        assert!(!antes.perdeu_so(&saindo(&[0]), &lista(&[2, 1])));
    }
}
