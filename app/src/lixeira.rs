use std::collections::HashSet;

use rookery::store::{Biblioteca, Erro, ItemId, Leitor, Limpeza, PRAZO_DA_LIXEIRA};

use crate::lugar::Lugar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uso {
    pub itens: usize,
    pub paginas: usize,
}

pub enum Ida {
    Feita,
    EmUso(Uso),
}

pub fn mover_se_ninguem_usa(biblioteca: &mut Biblioteca, itens: &[ItemId]) -> Result<Ida, Erro> {
    let uso = contar_uso(&biblioteca.leitor()?, itens)?;
    if uso.itens > 0 {
        return Ok(Ida::EmUso(uso));
    }
    biblioteca.mandar_para_lixeira(itens)?;
    Ok(Ida::Feita)
}

pub fn trazer_os_que_sobraram(biblioteca: &mut Biblioteca, itens: &[ItemId]) -> Result<(), Erro> {
    let na_lixeira: HashSet<ItemId> = biblioteca
        .leitor()?
        .identificadores(&Lugar::Lixeira.consulta())?
        .into_iter()
        .collect();
    let sobraram: Vec<ItemId> = itens
        .iter()
        .copied()
        .filter(|item| na_lixeira.contains(item))
        .collect();
    if sobraram.is_empty() {
        return Ok(());
    }
    biblioteca.trazer_da_lixeira(&sobraram)
}

pub fn apagar_vencidos(biblioteca: &mut Biblioteca) -> Result<Limpeza, Erro> {
    biblioteca.esvaziar_lixeira(PRAZO_DA_LIXEIRA)
}

fn contar_uso(leitor: &Leitor, itens: &[ItemId]) -> Result<Uso, Erro> {
    let mut usados = 0;
    let mut paginas = HashSet::new();
    for item in itens {
        let usos = leitor.usos(*item)?;
        usados += usize::from(!usos.is_empty());
        paginas.extend(usos.into_iter().map(|uso| (uso.app, uso.documento)));
    }
    Ok(Uso {
        itens: usados,
        paginas: paginas.len(),
    })
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use rookery::store::{Autor, Avaliacao, Biblioteca, Consulta, ItemId};
    use tempfile::TempDir;

    use super::{Ida, Uso, apagar_vencidos, mover_se_ninguem_usa};
    use crate::endereco::autor;
    use crate::lugar::Lugar;

    fn com_itens(quantos: usize) -> (TempDir, Biblioteca, Vec<ItemId>) {
        let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let mut biblioteca = Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
            .expect("a pasta é nova");
        let itens = (0..quantos)
            .map(|numero| {
                let arquivo = lugar.path().join(format!("{numero}.txt"));
                std::fs::write(&arquivo, numero.to_string()).expect("a pasta aceita escrita");
                biblioteca
                    .guardar(&arquivo)
                    .expect("o arquivo é guardado")
                    .item()
            })
            .collect();
        (lugar, biblioteca, itens)
    }

    fn usar(biblioteca: &Biblioteca, pagina: &str, itens: &[ItemId]) {
        Biblioteca::abrir(biblioteca.pasta(), Autor::tela("caderno"))
            .and_then(|mut caderno| caderno.dizer_usos(pagina, itens))
            .expect("o outro app avisa o uso");
    }

    fn na_lixeira(biblioteca: &Biblioteca) -> usize {
        contar(biblioteca, &Lugar::Lixeira.consulta())
    }

    fn contar(biblioteca: &Biblioteca, consulta: &Consulta) -> usize {
        biblioteca
            .leitor()
            .and_then(|leitor| leitor.contar(consulta))
            .expect("a biblioteca responde")
    }

    #[test]
    fn o_item_em_uso_diz_em_quantas_paginas_esta_e_nao_sai() {
        let (_lugar, mut biblioteca, itens) = com_itens(3);
        usar(&biblioteca, "Viagem.md", &itens[..2]);
        usar(&biblioteca, "Aves.md", &itens[..1]);
        let ida = mover_se_ninguem_usa(&mut biblioteca, &itens).expect("a biblioteca responde");
        let esperado = Uso {
            itens: 2,
            paginas: 2,
        };
        assert!(matches!(ida, Ida::EmUso(uso) if uso == esperado));
        assert_eq!(na_lixeira(&biblioteca), 0);
    }

    #[test]
    fn a_pagina_continua_a_mostrar_o_item_que_esta_na_lixeira() {
        let (_lugar, mut biblioteca, itens) = com_itens(1);
        usar(&biblioteca, "Viagem.md", &itens);
        biblioteca
            .mandar_para_lixeira(&itens)
            .expect("o item vai para a lixeira");
        let limpeza = biblioteca
            .esvaziar_lixeira(Duration::ZERO)
            .expect("a limpeza roda");
        assert_eq!((limpeza.itens, limpeza.em_uso), (0, 1));
        let original = biblioteca.original(itens[0]).expect("o item tem original");
        assert_eq!(std::fs::read(original).expect("o original abre"), b"0");
    }

    #[test]
    fn o_que_acabou_de_sair_espera_o_prazo() {
        let (_lugar, mut biblioteca, itens) = com_itens(2);
        assert!(matches!(
            mover_se_ninguem_usa(&mut biblioteca, &itens),
            Ok(Ida::Feita)
        ));
        let limpeza = apagar_vencidos(&mut biblioteca).expect("a limpeza roda");
        assert_eq!(limpeza.itens, 0);
        assert_eq!(na_lixeira(&biblioteca), 2);
    }

    #[test]
    fn trazer_de_volta_devolve_pasta_etiqueta_nota_e_avaliacao() {
        let (_lugar, mut biblioteca, itens) = com_itens(1);
        let pasta = biblioteca
            .criar_pasta("Aves", None)
            .expect("a pasta é criada");
        biblioteca
            .por_na_pasta(&itens, pasta)
            .and_then(|()| biblioteca.etiquetar(&itens, &["azul"]))
            .and_then(|()| biblioteca.anotar(itens[0], "vista no parque"))
            .and_then(|()| biblioteca.avaliar(&itens, Avaliacao::MAIOR))
            .expect("os dados são gravados");
        let ler = |biblioteca: &Biblioteca| {
            let leitor = biblioteca.leitor().expect("a biblioteca abre");
            let ficha = leitor.ficha(itens[0]).expect("o item existe");
            (ficha.pastas, ficha.etiquetas, ficha.nota, ficha.avaliacao)
        };
        let antes = ler(&biblioteca);
        biblioteca
            .mandar_para_lixeira(&itens)
            .and_then(|()| biblioteca.trazer_da_lixeira(&itens))
            .expect("o item vai e volta");
        assert_eq!(ler(&biblioteca), antes);
        assert_eq!(contar(&biblioteca, &Consulta::default()), 1);
    }
}
