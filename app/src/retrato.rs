use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use rookery::store::{Erro, Leitor, PastaId};

use crate::lista::Lista;
use crate::lugar::Lugar;
use crate::nomes::Nomes;
use crate::pastas::Arvore;

pub struct Retrato {
    pub visto: u64,
    pub lugar: Lugar,
    pub titulo: String,
    pub lista: Arc<Lista>,
    pub pastas: Arvore,
}

impl Retrato {
    pub fn ler(pasta: &Path, pedido: Lugar, nomes: Arc<Nomes>) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let visto = nomes.por_em_dia(&leitor)?;
        let pastas = Arvore::ler(&leitor)?;
        let (lugar, titulo) = lugar_que_existe(pedido, &pastas);
        let entradas = leitor.procurar(&lugar.consulta())?;
        Ok(Self {
            visto,
            lugar,
            titulo,
            lista: Arc::new(Lista::nova(entradas, nomes, leitor)),
            pastas,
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

fn lugar_que_existe(pedido: Lugar, pastas: &Arvore) -> (Lugar, String) {
    let titulo = match pedido {
        Lugar::Tudo => "Tudo",
        Lugar::Entrada => "Entrada",
        Lugar::Recentes => "Recentes",
        Lugar::SemEtiqueta => "Sem etiqueta",
        Lugar::Lixeira => "Lixeira",
        Lugar::Pasta(id) => match pastas.achar(id) {
            Some(pasta) => &pasta.nome,
            None => return lugar_que_existe(Lugar::Tudo, pastas),
        },
    };
    (pedido, titulo.to_owned())
}
