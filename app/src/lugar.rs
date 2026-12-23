use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rookery::store::{self, Consulta, PastaId, Regra};

const RECENTE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lugar {
    Tudo,
    Entrada,
    Recentes,
    SemEtiqueta,
    Lixeira,
    Pasta(PastaId),
}

impl Lugar {
    pub fn consulta(self) -> Consulta {
        let tudo = Consulta::default();
        match self {
            Self::Tudo => tudo,
            Self::Entrada => tudo.com(Regra::SemPasta),
            Self::Recentes => tudo.com(Regra::GuardadoDesde(milissegundos_atras(RECENTE))),
            Self::SemEtiqueta => tudo.com(Regra::SemEtiqueta),
            Self::Lixeira => Consulta {
                lugar: store::Lugar::Lixeira,
                ..tudo
            },
            Self::Pasta(pasta) => tudo.com(Regra::Pasta(pasta)),
        }
    }

    pub const fn destino(self) -> Option<PastaId> {
        match self {
            Self::Pasta(pasta) => Some(pasta),
            Self::Tudo | Self::Entrada | Self::Recentes | Self::SemEtiqueta | Self::Lixeira => None,
        }
    }
}

fn milissegundos_atras(quanto: Duration) -> i64 {
    SystemTime::now()
        .checked_sub(quanto)
        .and_then(|antes| antes.duration_since(UNIX_EPOCH).ok())
        .and_then(|desde| i64::try_from(desde.as_millis()).ok())
        .unwrap_or_default()
}
