use std::collections::{HashMap, HashSet};

use rookery::store::{Biblioteca, Consulta, Erro, ItemId, Leitor, Pasta, PastaId, Regra};

use crate::lixeira::trazer_os_que_sobraram;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Galho {
    pub id: PastaId,
    pub mae: Option<PastaId>,
    pub nome: String,
    pub fundura: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arvore {
    galhos: Vec<Galho>,
}

impl Arvore {
    pub fn ler(leitor: &Leitor) -> Result<Self, Erro> {
        leitor.pastas().map(Self::nova)
    }

    pub fn nova(pastas: Vec<Pasta>) -> Self {
        let existentes: HashSet<PastaId> = pastas.iter().map(|pasta| pasta.id).collect();
        let mut por_mae: HashMap<Option<PastaId>, Vec<Pasta>> = HashMap::new();
        for pasta in pastas {
            let mae = pasta.mae.filter(|mae| existentes.contains(mae));
            por_mae.entry(mae).or_default().push(pasta);
        }
        let mut arvore = Self::default();
        arvore.crescer(None, 0, &mut por_mae);
        arvore
    }

    fn crescer(
        &mut self,
        mae: Option<PastaId>,
        fundura: usize,
        por_mae: &mut HashMap<Option<PastaId>, Vec<Pasta>>,
    ) {
        for pasta in por_mae.remove(&mae).unwrap_or_default() {
            self.galhos.push(Galho {
                id: pasta.id,
                mae,
                nome: pasta.nome,
                fundura,
            });
            self.crescer(Some(pasta.id), fundura + 1, por_mae);
        }
    }

    pub fn galhos(&self) -> &[Galho] {
        &self.galhos
    }

    pub fn achar(&self, pasta: PastaId) -> Option<&Galho> {
        self.galhos.iter().find(|galho| galho.id == pasta)
    }

    pub fn com_as_de_dentro(&self, pasta: PastaId) -> &[Galho] {
        let Some(inicio) = self.galhos.iter().position(|galho| galho.id == pasta) else {
            return &[];
        };
        let fundura = self.galhos[inicio].fundura;
        let dentro = self.galhos[inicio + 1..]
            .iter()
            .take_while(|galho| galho.fundura > fundura)
            .count();
        &self.galhos[inicio..=inicio + dentro]
    }

    pub fn nome_com_a_mae(&self, galho: &Galho) -> String {
        match galho.mae.and_then(|mae| self.achar(mae)) {
            Some(mae) => format!("{}, em {}", galho.nome, mae.nome),
            None => galho.nome.clone(),
        }
    }
}

struct Morada {
    item: ItemId,
    pastas: Vec<PastaId>,
    em_uso: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ligacao {
    pasta: PastaId,
    itens: Vec<ItemId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrumacao {
    postos: Vec<Ligacao>,
    tirados: Vec<Ligacao>,
}

impl Arrumacao {
    pub fn mudados(&self) -> usize {
        self.postos
            .iter()
            .chain(&self.tirados)
            .flat_map(|ligacao| &ligacao.itens)
            .collect::<HashSet<_>>()
            .len()
    }

    fn por(&mut self, moradas: &[Morada], pasta: PastaId) {
        self.postos
            .extend(ligar(moradas, pasta, |esta| !esta.contains(&pasta)));
    }

    fn tirar(&mut self, moradas: &[Morada], pasta: PastaId) {
        self.tirados
            .extend(ligar(moradas, pasta, |esta| esta.contains(&pasta)));
    }

    fn fazer(self, biblioteca: &mut Biblioteca) -> Result<Self, Erro> {
        let mut feita = Self::default();
        if let Err(erro) = self.fazer_anotando(biblioteca, &mut feita) {
            let _vale_o_primeiro_erro = feita.desfazer(biblioteca);
            return Err(erro);
        }
        Ok(feita)
    }

    fn fazer_anotando(self, biblioteca: &mut Biblioteca, feita: &mut Self) -> Result<(), Erro> {
        for ligacao in self.postos {
            biblioteca.por_na_pasta(&ligacao.itens, ligacao.pasta)?;
            feita.postos.push(ligacao);
        }
        for ligacao in self.tirados {
            biblioteca.tirar_da_pasta(&ligacao.itens, ligacao.pasta)?;
            feita.tirados.push(ligacao);
        }
        Ok(())
    }

    pub fn desfazer(&self, biblioteca: &mut Biblioteca) -> Result<(), Erro> {
        por_nas_pastas(biblioteca, &self.tirados)?;
        tirar_das_pastas(biblioteca, &self.postos)
    }
}

pub fn criar_com(
    biblioteca: &mut Biblioteca,
    nome: &str,
    arrumar: impl FnOnce(&mut Biblioteca, PastaId) -> Result<Arrumacao, Erro>,
) -> Result<(PastaId, Arrumacao), Erro> {
    let pasta = biblioteca.criar_pasta(nome, None)?;
    match arrumar(biblioteca, pasta) {
        Ok(arrumacao) => Ok((pasta, arrumacao)),
        Err(erro) => {
            let _vale_o_primeiro_erro = biblioteca.apagar_pasta(pasta);
            Err(erro)
        }
    }
}

pub fn adicionar(
    biblioteca: &mut Biblioteca,
    itens: &[ItemId],
    pasta: PastaId,
) -> Result<Arrumacao, Erro> {
    let moradas = ler_moradas(&biblioteca.leitor()?, itens)?;
    let mut arrumacao = Arrumacao::default();
    arrumacao.por(&moradas, pasta);
    arrumacao.fazer(biblioteca)
}

pub fn tirar(
    biblioteca: &mut Biblioteca,
    itens: &[ItemId],
    pasta: PastaId,
) -> Result<Arrumacao, Erro> {
    let leitor = biblioteca.leitor()?;
    let moradas = ler_moradas(&leitor, itens)?;
    let mut arrumacao = Arrumacao::default();
    for galho in Arvore::ler(&leitor)?.com_as_de_dentro(pasta) {
        arrumacao.tirar(&moradas, galho.id);
    }
    arrumacao.fazer(biblioteca)
}

pub fn mover(
    biblioteca: &mut Biblioteca,
    itens: &[ItemId],
    de: PastaId,
    para: PastaId,
) -> Result<Arrumacao, Erro> {
    if de == para {
        return Ok(Arrumacao::default());
    }
    let leitor = biblioteca.leitor()?;
    let moradas = ler_moradas(&leitor, itens)?;
    let mut arrumacao = Arrumacao::default();
    arrumacao.por(&moradas, para);
    for galho in Arvore::ler(&leitor)?.com_as_de_dentro(de) {
        if galho.id != para {
            arrumacao.tirar(&moradas, galho.id);
        }
    }
    arrumacao.fazer(biblioteca)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Destino {
    #[default]
    Biblioteca,
    Lixeira,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conteudo {
    pub itens: usize,
    pub pastas: usize,
}

pub fn o_que_tem(leitor: &Leitor, pasta: PastaId) -> Result<Conteudo, Erro> {
    let pastas = Arvore::ler(leitor)?.com_as_de_dentro(pasta).len();
    if pastas == 0 {
        return Err(Erro::PastaInexistente);
    }
    Ok(Conteudo {
        itens: leitor.contar(&itens_da(pasta))?,
        pastas: pastas - 1,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apagada {
    pub mae: Option<PastaId>,
    pub pastas: Vec<PastaId>,
    pub na_lixeira: Vec<ItemId>,
}

pub fn apagar(
    biblioteca: &mut Biblioteca,
    pasta: PastaId,
    destino: Destino,
) -> Result<Apagada, Erro> {
    let leitor = biblioteca.leitor()?;
    let arvore = Arvore::ler(&leitor)?;
    let mae = arvore.achar(pasta).ok_or(Erro::PastaInexistente)?.mae;
    let pastas: Vec<PastaId> = arvore
        .com_as_de_dentro(pasta)
        .iter()
        .map(|galho| galho.id)
        .collect();
    let na_lixeira = match destino {
        Destino::Biblioteca => Vec::new(),
        Destino::Lixeira => que_so_estao_aqui(&leitor, pasta, &pastas)?,
    };
    apagar_com_os_itens(biblioteca, pasta, &na_lixeira)?;
    Ok(Apagada {
        mae,
        pastas,
        na_lixeira,
    })
}

fn apagar_com_os_itens(
    biblioteca: &mut Biblioteca,
    pasta: PastaId,
    itens: &[ItemId],
) -> Result<(), Erro> {
    biblioteca.apagar_pasta(pasta)?;
    if itens.is_empty() {
        return Ok(());
    }
    if let Err(erro) = biblioteca.mandar_para_lixeira(itens) {
        let _vale_o_primeiro_erro = biblioteca.trazer_pasta(pasta);
        return Err(erro);
    }
    Ok(())
}

impl Apagada {
    pub fn trazer(&self, biblioteca: &mut Biblioteca) -> Result<(), Erro> {
        let arvore = Arvore::ler(&biblioteca.leitor()?)?;
        if let Some(pasta) = self.pastas.first()
            && arvore.achar(*pasta).is_none()
        {
            biblioteca.trazer_pasta(*pasta)?;
        }
        trazer_os_que_sobraram(biblioteca, &self.na_lixeira)
    }
}

fn que_so_estao_aqui(
    leitor: &Leitor,
    pasta: PastaId,
    apagadas: &[PastaId],
) -> Result<Vec<ItemId>, Erro> {
    let itens = leitor.identificadores(&itens_da(pasta))?;
    let so_aqui = ler_moradas(leitor, &itens)?
        .into_iter()
        .filter(|morada| {
            !morada.em_uso && morada.pastas.iter().all(|pasta| apagadas.contains(pasta))
        })
        .map(|morada| morada.item)
        .collect();
    Ok(so_aqui)
}

fn itens_da(pasta: PastaId) -> Consulta {
    Consulta::default().com(Regra::Pasta(pasta))
}

fn ler_moradas(leitor: &Leitor, itens: &[ItemId]) -> Result<Vec<Morada>, Erro> {
    itens
        .iter()
        .map(|item| {
            let ficha = leitor.ficha(*item)?;
            Ok(Morada {
                item: *item,
                pastas: ficha.pastas,
                em_uso: !ficha.usos.is_empty(),
            })
        })
        .collect()
}

fn ligar(moradas: &[Morada], pasta: PastaId, muda: impl Fn(&[PastaId]) -> bool) -> Option<Ligacao> {
    let itens: Vec<ItemId> = moradas
        .iter()
        .filter(|morada| muda(&morada.pastas))
        .map(|morada| morada.item)
        .collect();
    (!itens.is_empty()).then_some(Ligacao { pasta, itens })
}

fn por_nas_pastas(biblioteca: &mut Biblioteca, ligacoes: &[Ligacao]) -> Result<(), Erro> {
    ligacoes
        .iter()
        .try_for_each(|ligacao| biblioteca.por_na_pasta(&ligacao.itens, ligacao.pasta))
}

fn tirar_das_pastas(biblioteca: &mut Biblioteca, ligacoes: &[Ligacao]) -> Result<(), Erro> {
    ligacoes
        .iter()
        .try_for_each(|ligacao| biblioteca.tirar_da_pasta(&ligacao.itens, ligacao.pasta))
}

#[cfg(test)]
mod testes {
    use std::path::Path;

    use rookery::store::{Autor, Biblioteca, Consulta, ItemId, PastaId};
    use tempfile::TempDir;

    use super::{
        Arrumacao, Arvore, Conteudo, Destino, Ligacao, adicionar, apagar, apagar_com_os_itens,
        criar_com, mover, o_que_tem, tirar,
    };
    use crate::endereco::autor;
    use crate::lugar::Lugar;
    use crate::retrato::Contagens;

    fn bytes_no_disco(pasta: &Path) -> u64 {
        std::fs::read_dir(pasta)
            .expect("a pasta existe")
            .map(|entrada| {
                let caminho = entrada.expect("a pasta é legível").path();
                if caminho.is_dir() {
                    bytes_no_disco(&caminho)
                } else {
                    caminho.metadata().expect("o arquivo existe").len()
                }
            })
            .sum()
    }

    struct Bancada {
        lugar: TempDir,
        biblioteca: Biblioteca,
    }

    impl Bancada {
        fn nova() -> Self {
            let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
            let biblioteca = Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
                .expect("a pasta é nova");
            Self { lugar, biblioteca }
        }

        fn guardar(&mut self, nomes: &[&str]) -> Vec<ItemId> {
            nomes
                .iter()
                .map(|nome| {
                    let arquivo = self.lugar.path().join(nome);
                    std::fs::write(&arquivo, nome).expect("a pasta aceita escrita");
                    self.biblioteca
                        .guardar(&arquivo)
                        .expect("o arquivo é guardado")
                        .item()
                })
                .collect()
        }

        fn pasta(&mut self, nome: &str, mae: Option<PastaId>) -> PastaId {
            self.biblioteca
                .criar_pasta(nome, mae)
                .expect("a pasta é criada")
        }

        fn por(&mut self, itens: &[ItemId], pasta: PastaId) {
            self.biblioteca
                .por_na_pasta(itens, pasta)
                .expect("os itens entram na pasta");
        }

        fn quantos(&self, lugar: Lugar) -> usize {
            self.contagens()
                .do_lugar(lugar)
                .expect("o lugar tem contagem")
        }

        fn contagens(&self) -> Contagens {
            Contagens::ler(self.biblioteca.pasta()).expect("a biblioteca responde")
        }

        fn pastas_de(&self, item: ItemId) -> Vec<PastaId> {
            self.biblioteca
                .leitor()
                .and_then(|leitor| leitor.ficha(item))
                .expect("o item existe")
                .pastas
        }

        fn nomes_das_pastas(&self) -> Vec<(String, usize)> {
            self.biblioteca
                .leitor()
                .and_then(|leitor| Arvore::ler(&leitor))
                .expect("a biblioteca responde")
                .galhos()
                .iter()
                .map(|galho| (galho.nome.clone(), galho.fundura))
                .collect()
        }
    }

    #[test]
    fn o_item_em_tres_pastas_ocupa_o_espaco_de_um() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["pega.txt"]);
        let ocupado = |bancada: &Bancada| {
            let originais = bancada.biblioteca.pasta().join("originais");
            (bancada.contagens().bytes, bytes_no_disco(&originais))
        };
        let antes = ocupado(&bancada);
        for nome in ["Aves", "Pretas", "Brancas"] {
            let pasta = bancada.pasta(nome, None);
            adicionar(&mut bancada.biblioteca, &itens, pasta).expect("o item entra na pasta");
        }
        assert_eq!(bancada.pastas_de(itens[0]).len(), 3);
        assert_eq!(bancada.quantos(Lugar::Tudo), 1);
        assert_eq!(ocupado(&bancada), antes);
    }

    #[test]
    fn tirar_de_uma_pasta_nao_tira_das_outras() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["pega.txt"]);
        let (aves, pretas) = (bancada.pasta("Aves", None), bancada.pasta("Pretas", None));
        bancada.por(&itens, aves);
        bancada.por(&itens, pretas);
        let arrumacao = tirar(&mut bancada.biblioteca, &itens, aves).expect("o item sai da pasta");
        assert_eq!(bancada.pastas_de(itens[0]), [pretas]);
        arrumacao
            .desfazer(&mut bancada.biblioteca)
            .expect("o item volta");
        assert_eq!(bancada.pastas_de(itens[0]), [aves, pretas]);
    }

    #[test]
    fn tirar_da_pasta_aberta_tira_tambem_das_que_estao_dentro_dela() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["pega.txt"]);
        let mae = bancada.pasta("Referências", None);
        let filha = bancada.pasta("Pássaros", Some(mae));
        bancada.por(&itens, filha);
        let arrumacao = tirar(&mut bancada.biblioteca, &itens, mae).expect("o item sai da pasta");
        assert_eq!(bancada.quantos(Lugar::Pasta(mae)), 0);
        arrumacao
            .desfazer(&mut bancada.biblioteca)
            .expect("o item volta");
        assert_eq!(bancada.pastas_de(itens[0]), [filha]);
    }

    #[test]
    fn desfazer_nao_tira_da_pasta_quem_ja_estava_nela() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["gralha.txt", "pega.txt"]);
        let aves = bancada.pasta("Aves", None);
        bancada.por(&itens[..1], aves);
        let arrumacao = adicionar(&mut bancada.biblioteca, &itens, aves).expect("os itens entram");
        assert_eq!(arrumacao.mudados(), 1);
        arrumacao
            .desfazer(&mut bancada.biblioteca)
            .expect("só o novo sai");
        assert_eq!(bancada.pastas_de(itens[0]), [aves]);
        assert!(bancada.pastas_de(itens[1]).is_empty());
    }

    #[test]
    fn a_contagem_acompanha_mover_apagar_e_desfazer() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "gralha.txt", "pega.txt"]);
        let mae = bancada.pasta("Referências", None);
        let filha = bancada.pasta("Pássaros", Some(mae));
        let outra = bancada.pasta("Cartazes", None);
        bancada.por(&itens[..2], filha);
        bancada.por(&itens[2..], outra);
        let contar = |bancada: &Bancada| {
            [
                Lugar::Entrada,
                Lugar::Pasta(mae),
                Lugar::Pasta(filha),
                Lugar::Pasta(outra),
            ]
            .map(|lugar| bancada.contagens().do_lugar(lugar))
        };
        let antes = [Some(0), Some(2), Some(2), Some(1)];
        assert_eq!(contar(&bancada), antes);
        let movidos = mover(&mut bancada.biblioteca, &itens[..1], filha, outra)
            .expect("o item muda de pasta");
        assert_eq!(contar(&bancada), [Some(0), Some(1), Some(1), Some(2)]);
        movidos
            .desfazer(&mut bancada.biblioteca)
            .expect("o item volta");
        assert_eq!(contar(&bancada), antes);
        let apagada =
            apagar(&mut bancada.biblioteca, mae, Destino::Biblioteca).expect("a pasta sai");
        assert_eq!(contar(&bancada), [Some(2), None, None, Some(1)]);
        assert_eq!(bancada.quantos(Lugar::Tudo), 3);
        apagada
            .trazer(&mut bancada.biblioteca)
            .expect("a pasta volta");
        assert_eq!(contar(&bancada), antes);
    }

    #[test]
    fn mover_para_a_pasta_de_dentro_deixa_o_item_so_nela() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "pega.txt"]);
        let mae = bancada.pasta("Referências", None);
        let passaros = bancada.pasta("Pássaros", Some(mae));
        let cartazes = bancada.pasta("Cartazes", Some(mae));
        bancada.por(&itens[..1], mae);
        bancada.por(&itens[1..], cartazes);
        mover(&mut bancada.biblioteca, &itens, mae, passaros).expect("os itens mudam de pasta");
        assert_eq!(bancada.pastas_de(itens[0]), [passaros]);
        assert_eq!(bancada.pastas_de(itens[1]), [passaros]);
    }

    #[test]
    fn soltar_na_propria_pasta_nao_muda_nada() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["pega.txt"]);
        let mae = bancada.pasta("Referências", None);
        let filha = bancada.pasta("Pássaros", Some(mae));
        bancada.por(&itens, filha);
        let nada = mover(&mut bancada.biblioteca, &itens, mae, mae).expect("nada muda");
        assert_eq!(nada.mudados(), 0);
        assert_eq!(bancada.pastas_de(itens[0]), [filha]);
    }

    #[test]
    fn se_a_pasta_de_destino_sumiu_o_item_fica_onde_estava() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["pega.txt"]);
        let (aves, sumida) = (bancada.pasta("Aves", None), bancada.pasta("Sumida", None));
        bancada.por(&itens, aves);
        bancada
            .biblioteca
            .apagar_pasta(sumida)
            .expect("a pasta sai");
        assert!(mover(&mut bancada.biblioteca, &itens, aves, sumida).is_err());
        assert_eq!(bancada.pastas_de(itens[0]), [aves]);
    }

    #[test]
    fn apagar_com_os_itens_deixa_os_de_outra_pasta_e_os_de_uma_pagina() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "gralha.txt", "pega.txt", "tucano.txt"]);
        let mae = bancada.pasta("Referências", None);
        let filha = bancada.pasta("Pássaros", Some(mae));
        let outra = bancada.pasta("Cartazes", None);
        bancada.por(&itens[..3], filha);
        bancada.por(&itens[3..], mae);
        bancada.por(&itens[1..2], outra);
        Biblioteca::abrir(bancada.biblioteca.pasta(), Autor::tela("caderno"))
            .and_then(|mut caderno| caderno.dizer_usos("Aves.md", &itens[2..3]))
            .expect("o outro app avisa o uso");
        let apagada = apagar(&mut bancada.biblioteca, mae, Destino::Lixeira).expect("a pasta sai");
        let mut esperados = vec![itens[0], itens[3]];
        let mut na_lixeira = apagada.na_lixeira.clone();
        esperados.sort();
        na_lixeira.sort();
        assert_eq!(na_lixeira, esperados);
        assert_eq!(bancada.quantos(Lugar::Lixeira), 2);
        assert_eq!(bancada.quantos(Lugar::Tudo), 2);
        apagada
            .trazer(&mut bancada.biblioteca)
            .expect("a pasta volta com os itens");
        assert_eq!(bancada.quantos(Lugar::Pasta(mae)), 4);
        assert_eq!(bancada.quantos(Lugar::Lixeira), 0);
    }

    #[test]
    fn se_tirar_falha_no_meio_o_item_volta_a_estar_so_onde_estava() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "pega.txt"]);
        let de_outra_biblioteca = Bancada::nova().guardar(&["tucano.txt"]);
        let (aves, pretas) = (bancada.pasta("Aves", None), bancada.pasta("Pretas", None));
        let cartazes = bancada.pasta("Cartazes", None);
        bancada.por(&itens, aves);
        bancada.por(&itens, pretas);
        let ligar = |pasta, itens: &[ItemId]| Ligacao {
            pasta,
            itens: itens.to_vec(),
        };
        let arrumacao = Arrumacao {
            postos: vec![ligar(cartazes, &itens)],
            tirados: vec![ligar(aves, &itens), ligar(pretas, &de_outra_biblioteca)],
        };
        assert!(arrumacao.fazer(&mut bancada.biblioteca).is_err());
        for item in itens {
            assert_eq!(bancada.pastas_de(item), [aves, pretas]);
        }
    }

    #[test]
    fn se_nao_da_para_arrumar_a_pasta_nova_nao_fica() {
        let mut bancada = Bancada::nova();
        let de_outra_biblioteca = Bancada::nova().guardar(&["tucano.txt"]);
        let criada = criar_com(&mut bancada.biblioteca, "Aves", |biblioteca, pasta| {
            adicionar(biblioteca, &de_outra_biblioteca, pasta)
        });
        assert!(criada.is_err());
        assert!(bancada.nomes_das_pastas().is_empty());
    }

    #[test]
    fn se_a_lixeira_recusa_um_item_a_pasta_volta_e_nenhum_item_sai() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "pega.txt"]);
        let aves = bancada.pasta("Aves", None);
        bancada.por(&itens, aves);
        bancada
            .biblioteca
            .mandar_para_lixeira(&itens[1..])
            .expect("o item vai para a lixeira");
        assert!(apagar_com_os_itens(&mut bancada.biblioteca, aves, &itens).is_err());
        assert_eq!(bancada.nomes_das_pastas(), [("Aves".to_owned(), 0)]);
        assert_eq!(bancada.quantos(Lugar::Pasta(aves)), 1);
        assert_eq!(bancada.quantos(Lugar::Lixeira), 1);
    }

    #[test]
    fn se_a_pasta_ja_voltou_desfazer_ainda_traz_os_itens() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "pega.txt"]);
        let aves = bancada.pasta("Aves", None);
        bancada.por(&itens, aves);
        let apagada = apagar(&mut bancada.biblioteca, aves, Destino::Lixeira).expect("a pasta sai");
        bancada
            .biblioteca
            .trazer_pasta(aves)
            .expect("a pasta volta por outro caminho");
        apagada
            .trazer(&mut bancada.biblioteca)
            .expect("os itens voltam");
        assert_eq!(bancada.quantos(Lugar::Pasta(aves)), 2);
        assert_eq!(bancada.quantos(Lugar::Lixeira), 0);
    }

    #[test]
    fn a_pergunta_de_apagar_conta_cada_item_uma_vez() {
        let mut bancada = Bancada::nova();
        let itens = bancada.guardar(&["corvo.txt", "pega.txt"]);
        let mae = bancada.pasta("Referências", None);
        let filha = bancada.pasta("Pássaros", Some(mae));
        bancada.por(&itens, mae);
        bancada.por(&itens[..1], filha);
        let leitor = bancada.biblioteca.leitor().expect("a biblioteca abre");
        let conteudo = o_que_tem(&leitor, mae).expect("a pasta existe");
        assert_eq!(
            conteudo,
            Conteudo {
                itens: 2,
                pastas: 1
            }
        );
        assert_eq!(leitor.contar(&Consulta::default()).ok(), Some(2));
    }

    #[test]
    fn as_pastas_vem_em_arvore_e_cada_nivel_em_ordem_alfabetica() {
        let mut bancada = Bancada::nova();
        let referencias = bancada.pasta("Referências", None);
        let passaros = bancada.pasta("Pássaros", Some(referencias));
        bancada.pasta("Corvídeos", Some(passaros));
        bancada.pasta("Cartazes", Some(referencias));
        bancada.pasta("Fontes", None);
        let esperado = [
            ("Fontes", 0),
            ("Referências", 0),
            ("Cartazes", 1),
            ("Pássaros", 1),
            ("Corvídeos", 2),
        ]
        .map(|(nome, fundura)| (nome.to_owned(), fundura));
        assert_eq!(bancada.nomes_das_pastas(), esperado);
    }
}
