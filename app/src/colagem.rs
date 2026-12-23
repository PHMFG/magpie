use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rookery::store::{Biblioteca, Erro, ItemId, PastaId, dia_escrito};

pub struct ImagemColada {
    pub bytes: Vec<u8>,
    pub extensao: &'static str,
}

pub fn guardar_imagem(
    biblioteca: &mut Biblioteca,
    imagem: &ImagemColada,
    destino: Option<PastaId>,
) -> Result<ItemId, Erro> {
    let provisoria = tempfile::tempdir().map_err(|causa| falha(&std::env::temp_dir(), causa))?;
    let arquivo = provisoria.path().join(nome_de_hoje(imagem.extensao)?);
    std::fs::write(&arquivo, &imagem.bytes).map_err(|causa| falha(&arquivo, causa))?;
    let item = biblioteca.guardar(&arquivo)?.item();
    if let Some(pasta) = destino {
        biblioteca.por_na_pasta(&[item], pasta)?;
    }
    Ok(item)
}

fn nome_de_hoje(extensao: &str) -> Result<String, Erro> {
    let agora = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|desde| i64::try_from(desde.as_millis()).ok())
        .unwrap_or_default();
    Ok(format!("Imagem colada {}.{extensao}", dia_escrito(agora)?))
}

fn falha(caminho: &Path, causa: std::io::Error) -> Erro {
    Erro::Arquivo {
        caminho: caminho.to_owned(),
        causa,
    }
}

#[cfg(test)]
mod testes {
    use rookery::store::{Biblioteca, Erro};

    use super::{ImagemColada, guardar_imagem};
    use crate::endereco::autor;

    const IMAGEM: ImagemColada = ImagemColada {
        bytes: Vec::new(),
        extensao: "png",
    };

    #[test]
    fn a_imagem_colada_fica_na_pasta_aberta_com_os_mesmos_bytes() {
        let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let mut biblioteca = Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
            .expect("a pasta é nova");
        let pasta = biblioteca
            .criar_pasta("Aves", None)
            .expect("a pasta é criada");
        let imagem = ImagemColada {
            bytes: b"uma imagem".to_vec(),
            ..IMAGEM
        };
        let item = guardar_imagem(&mut biblioteca, &imagem, Some(pasta)).expect("a imagem entra");
        let ficha = biblioteca
            .leitor()
            .and_then(|leitor| leitor.ficha(item))
            .expect("o item existe");
        assert_eq!(ficha.pastas, [pasta]);
        assert!(ficha.nome.starts_with("Imagem colada 20"));
        assert_eq!(ficha.formato, "png");
        assert_eq!(
            std::fs::read(ficha.original).expect("o original abre"),
            b"uma imagem"
        );
    }

    #[test]
    fn a_pasta_que_sumiu_nao_perde_a_imagem() {
        let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
        let mut biblioteca = Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
            .expect("a pasta é nova");
        let pasta = biblioteca
            .criar_pasta("Aves", None)
            .and_then(|pasta| biblioteca.apagar_pasta(pasta).map(|()| pasta))
            .expect("a pasta nasce e some");
        let guardou = guardar_imagem(&mut biblioteca, &IMAGEM, Some(pasta));
        assert!(matches!(guardou, Err(Erro::PastaInexistente)));
        let quantos = biblioteca.leitor().and_then(|leitor| leitor.quantos());
        assert_eq!(quantos.ok(), Some(1));
    }
}
