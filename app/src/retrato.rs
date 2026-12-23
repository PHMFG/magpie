use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use rookery::store::{Erro, Leitor, Pasta, PastaId};
use rookery::ui::NivelDaBarra;

use crate::lista::Lista;
use crate::lugar::Lugar;
use crate::nomes::Nomes;

pub struct PastaNaBarra {
    pub id: PastaId,
    pub nome: String,
    pub nivel: NivelDaBarra,
}

pub struct Retrato {
    pub visto: u64,
    pub lugar: Lugar,
    pub titulo: String,
    pub lista: Arc<Lista>,
    pub pastas: Vec<PastaNaBarra>,
}

impl Retrato {
    pub fn ler(pasta: &Path, pedido: Lugar, nomes: Arc<Nomes>) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let visto = nomes.por_em_dia(&leitor)?;
        let pastas = leitor.pastas()?;
        let (lugar, titulo) = lugar_que_existe(pedido, &pastas);
        let entradas = leitor.procurar(&lugar.consulta())?;
        Ok(Self {
            visto,
            lugar,
            titulo,
            lista: Arc::new(Lista::nova(entradas, nomes, leitor)),
            pastas: na_barra(&pastas),
        })
    }
}

pub struct Contagens {
    pub tudo: usize,
    pub entrada: usize,
    pub sem_etiqueta: usize,
    pub lixeira: usize,
    pub pastas: HashMap<PastaId, usize>,
    pub bytes: u64,
}

impl Contagens {
    pub fn ler(pasta: &Path) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let contar = |lugar: Lugar| leitor.contar(&lugar.consulta());
        let pastas = leitor
            .pastas()?
            .into_iter()
            .map(|pasta| Ok((pasta.id, contar(Lugar::Pasta(pasta.id))?)))
            .collect::<Result<_, Erro>>()?;
        Ok(Self {
            tudo: contar(Lugar::Tudo)?,
            entrada: contar(Lugar::Entrada)?,
            sem_etiqueta: contar(Lugar::SemEtiqueta)?,
            lixeira: contar(Lugar::Lixeira)?,
            pastas,
            bytes: leitor.resumo()?.bytes,
        })
    }

    pub fn do_lugar(&self, lugar: Lugar) -> Option<usize> {
        match lugar {
            Lugar::Tudo => Some(self.tudo),
            Lugar::Entrada => Some(self.entrada),
            Lugar::Recentes => None,
            Lugar::SemEtiqueta => Some(self.sem_etiqueta),
            Lugar::Lixeira => Some(self.lixeira),
            Lugar::Pasta(pasta) => self.pastas.get(&pasta).copied(),
        }
    }
}

fn lugar_que_existe(pedido: Lugar, pastas: &[Pasta]) -> (Lugar, String) {
    let titulo = match pedido {
        Lugar::Tudo => "Tudo",
        Lugar::Entrada => "Entrada",
        Lugar::Recentes => "Recentes",
        Lugar::SemEtiqueta => "Sem etiqueta",
        Lugar::Lixeira => "Lixeira",
        Lugar::Pasta(id) => match pastas.iter().find(|pasta| pasta.id == id) {
            Some(pasta) => &pasta.nome,
            None => return lugar_que_existe(Lugar::Tudo, pastas),
        },
    };
    (pedido, titulo.to_owned())
}

fn na_barra(pastas: &[Pasta]) -> Vec<PastaNaBarra> {
    let dentro_de = |mae: Option<PastaId>, nivel| {
        pastas
            .iter()
            .filter(move |pasta| pasta.mae == mae)
            .map(move |pasta| PastaNaBarra {
                id: pasta.id,
                nome: pasta.nome.clone(),
                nivel,
            })
    };
    dentro_de(None, NivelDaBarra::Primeiro)
        .flat_map(|primeira| {
            let filhas = dentro_de(Some(primeira.id), NivelDaBarra::Segundo);
            std::iter::once(primeira).chain(filhas)
        })
        .collect()
}
