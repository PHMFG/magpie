use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::vec::IntoIter;

use rookery::store::{Biblioteca, Erro, ItemId, Pasta, PastaId, Preparado, em_paralelo};

const ARQUIVOS_POR_PASSO: usize = 8;

pub enum Motivo {
    Falhou(Erro),
    PastaFechada,
    SemVez,
}

pub struct DeFora {
    pub caminho: PathBuf,
    pub motivo: Motivo,
}

impl DeFora {
    pub const fn sem_vez(caminho: PathBuf) -> Self {
        Self {
            caminho,
            motivo: Motivo::SemVez,
        }
    }
}

pub struct Importacao {
    biblioteca: Biblioteca,
    destino: Option<PastaId>,
    pastas_antigas: Vec<Pasta>,
    pastas: Vec<PastaAchada>,
    pendentes: IntoIter<Achado>,
    total: usize,
    guardados: usize,
    falhas: Vec<DeFora>,
    sem_vez: Vec<PathBuf>,
}

impl Importacao {
    pub fn nova(
        biblioteca: Biblioteca,
        origens: &[PathBuf],
        destino: Option<PastaId>,
    ) -> Result<Self, Erro> {
        let mut achados = Achados::fora_de(biblioteca.pasta());
        for origem in origens {
            achados.juntar(origem, None);
        }
        Ok(Self {
            pastas_antigas: biblioteca.leitor()?.pastas()?,
            biblioteca,
            destino,
            pastas: achados.pastas,
            total: achados.arquivos.len() + achados.falhas.len(),
            pendentes: achados.arquivos.into_iter(),
            guardados: 0,
            falhas: achados.falhas,
            sem_vez: Vec::new(),
        })
    }

    pub const fn destino(&self) -> Option<PastaId> {
        self.destino
    }

    pub const fn trouxe_pastas(&self) -> bool {
        !self.pastas.is_empty()
    }

    pub const fn total(&self) -> usize {
        self.total
    }

    pub fn feitos(&self) -> usize {
        self.total - self.pendentes.len()
    }

    pub const fn guardados(&self) -> usize {
        self.guardados
    }

    pub fn falhas(&self) -> &[DeFora] {
        &self.falhas
    }

    pub const fn quantos_de_fora(&self) -> usize {
        self.total - self.guardados
    }

    pub fn de_fora(self) -> Vec<DeFora> {
        let pendentes = self.pendentes.map(|achado| achado.caminho);
        let sem_vez = self.sem_vez.into_iter().chain(pendentes);
        let mut de_fora = self.falhas;
        de_fora.extend(sem_vez.map(DeFora::sem_vez));
        de_fora
    }

    pub fn falta(&self) -> bool {
        !self.pendentes.as_slice().is_empty()
            || self.pastas.iter().any(|pasta| pasta.criada.is_none())
    }

    pub fn avancar(&mut self) -> Result<(), Erro> {
        let passo: Vec<Achado> = self.pendentes.by_ref().take(ARQUIVOS_POR_PASSO).collect();
        let pasta = self.biblioteca.pasta().to_owned();
        let preparados = em_paralelo(&passo, &|_, _| {}, |achado| {
            Biblioteca::preparar(&pasta, &achado.caminho)
        });
        let (prontos, achados, impedimento) = self.separar(passo, preparados);
        self.registrar(&prontos, achados)?;
        if let Some(erro) = impedimento {
            return Err(erro);
        }
        if self.pendentes.as_slice().is_empty() {
            self.criar_as_que_faltam()?;
        }
        Ok(())
    }

    fn separar(
        &mut self,
        passo: Vec<Achado>,
        preparados: Vec<Result<Preparado, Erro>>,
    ) -> (Vec<Preparado>, Vec<Achado>, Option<Erro>) {
        let mut prontos = Vec::new();
        let mut achados = Vec::new();
        let mut impedimento = None;
        for (achado, preparado) in passo.into_iter().zip(preparados) {
            match preparado {
                Ok(pronto) => {
                    prontos.push(pronto);
                    achados.push(achado);
                }
                Err(erro) if impede_os_seguintes(&erro) => {
                    self.sem_vez.push(achado.caminho);
                    impedimento = Some(erro);
                }
                Err(erro) => self.falhas.push(DeFora {
                    caminho: achado.caminho,
                    motivo: Motivo::Falhou(erro),
                }),
            }
        }
        (prontos, achados, impedimento)
    }

    fn registrar(&mut self, prontos: &[Preparado], achados: Vec<Achado>) -> Result<(), Erro> {
        let guardados = match self.biblioteca.registrar(prontos) {
            Ok(guardados) => guardados,
            Err(erro) => {
                let caminhos = achados.into_iter().map(|achado| achado.caminho);
                self.sem_vez.extend(caminhos);
                return Err(erro);
            }
        };
        self.guardados += guardados.len();
        let mut por_pasta: BTreeMap<Option<usize>, Vec<ItemId>> = BTreeMap::new();
        for (guardado, achado) in guardados.into_iter().zip(achados) {
            let itens = por_pasta.entry(achado.pasta).or_default();
            itens.push(guardado.item());
        }
        for (lugar, itens) in por_pasta {
            if let Some(pasta) = self.pasta_do_lugar(lugar)? {
                self.biblioteca.por_na_pasta(&itens, pasta)?;
            }
        }
        Ok(())
    }

    fn pasta_do_lugar(&mut self, lugar: Option<usize>) -> Result<Option<PastaId>, Erro> {
        let Some(onde) = lugar else {
            return Ok(self.destino);
        };
        if let Some(criada) = self.pastas[onde].criada {
            return Ok(Some(criada));
        }
        let mae = self.pasta_do_lugar(self.pastas[onde].mae)?;
        let nome = &self.pastas[onde].nome;
        let antiga = self
            .pastas_antigas
            .iter()
            .find(|pasta| pasta.mae == mae && pasta.nome == *nome);
        let pasta = match antiga {
            Some(antiga) => antiga.id,
            None => self.biblioteca.criar_pasta(nome, mae)?,
        };
        self.pastas[onde].criada = Some(pasta);
        Ok(Some(pasta))
    }

    fn criar_as_que_faltam(&mut self) -> Result<(), Erro> {
        for onde in 0..self.pastas.len() {
            self.pasta_do_lugar(Some(onde))?;
        }
        Ok(())
    }
}

const fn impede_os_seguintes(erro: &Erro) -> bool {
    matches!(
        erro,
        Erro::DiscoCheio { .. } | Erro::BibliotecaNaoEncontrada { .. }
    )
}

struct Achado {
    caminho: PathBuf,
    pasta: Option<usize>,
}

struct PastaAchada {
    nome: String,
    mae: Option<usize>,
    criada: Option<PastaId>,
}

struct Achados {
    biblioteca: PathBuf,
    pastas: Vec<PastaAchada>,
    arquivos: Vec<Achado>,
    falhas: Vec<DeFora>,
}

impl Achados {
    fn fora_de(biblioteca: &Path) -> Self {
        Self {
            biblioteca: inteiro(biblioteca),
            pastas: Vec::new(),
            arquivos: Vec::new(),
            falhas: Vec::new(),
        }
    }

    fn juntar(&mut self, caminho: &Path, mae: Option<usize>) {
        if inteiro(caminho).starts_with(&self.biblioteca) {
            return;
        }
        match caminho.metadata() {
            Ok(dados) if dados.is_dir() => self.juntar_pasta(caminho, mae),
            Ok(dados) if dados.is_file() => self.arquivos.push(Achado {
                caminho: caminho.to_owned(),
                pasta: mae,
            }),
            Ok(_) => {}
            Err(causa) => {
                let caminho = caminho.to_owned();
                let erro = Erro::Arquivo {
                    caminho: caminho.clone(),
                    causa,
                };
                self.falhas.push(DeFora {
                    caminho,
                    motivo: Motivo::Falhou(erro),
                });
            }
        }
    }

    fn juntar_pasta(&mut self, caminho: &Path, mae: Option<usize>) {
        let Some(nome) = caminho.file_name() else {
            return;
        };
        let Ok(mut dentro) = conteudo(caminho) else {
            self.falhas.push(DeFora {
                caminho: caminho.to_owned(),
                motivo: Motivo::PastaFechada,
            });
            return;
        };
        dentro.sort();
        let esta = self.pastas.len();
        self.pastas.push(PastaAchada {
            nome: nome.to_string_lossy().into_owned(),
            mae,
            criada: None,
        });
        for filho in dentro {
            if !escondido(&filho) && !atalho_de_pasta(&filho) {
                self.juntar(&filho, Some(esta));
            }
        }
    }
}

fn conteudo(pasta: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::read_dir(pasta)?
        .map(|entrada| Ok(entrada?.path()))
        .collect()
}

fn escondido(caminho: &Path) -> bool {
    caminho
        .file_name()
        .is_some_and(|nome| nome.as_encoded_bytes().starts_with(b"."))
}

fn atalho_de_pasta(caminho: &Path) -> bool {
    caminho.is_symlink() && caminho.is_dir()
}

fn inteiro(caminho: &Path) -> PathBuf {
    caminho
        .canonicalize()
        .unwrap_or_else(|_| caminho.to_owned())
}

#[cfg(test)]
mod testes {
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use rookery::store::{Biblioteca, Consulta, Erro, Leitor, Regra};
    use tempfile::TempDir;

    use super::{ARQUIVOS_POR_PASSO, DeFora, Importacao, Motivo};
    use crate::endereco::autor;

    struct Bancada {
        lugar: TempDir,
    }

    impl Bancada {
        fn nova() -> Self {
            let lugar = tempfile::tempdir().expect("a pasta temporária aceita escrita");
            Biblioteca::abrir_ou_criar(lugar.path().join("biblioteca"), autor())
                .expect("a pasta é nova");
            Self { lugar }
        }

        fn escrever(&self, nome: &str) -> PathBuf {
            let caminho = self.lugar.path().join(nome);
            let pasta = caminho.parent().expect("o arquivo fica em uma pasta");
            fs::create_dir_all(pasta).expect("a pasta temporária aceita escrita");
            fs::write(&caminho, nome).expect("a pasta temporária aceita escrita");
            caminho
        }

        fn biblioteca(&self) -> Biblioteca {
            Biblioteca::abrir(self.lugar.path().join("biblioteca"), autor())
                .expect("a biblioteca abre")
        }

        fn importacao(&self, origens: &[PathBuf]) -> Importacao {
            Importacao::nova(self.biblioteca(), origens, None).expect("a biblioteca responde")
        }

        fn importar(&self, origens: &[PathBuf]) -> Importacao {
            let mut importacao = self.importacao(origens);
            while importacao.falta() {
                importacao.avancar().expect("os arquivos entram");
            }
            importacao
        }

        fn leitor(&self) -> Leitor {
            self.biblioteca().leitor().expect("a biblioteca abre")
        }

        fn quantos(&self) -> usize {
            self.leitor()
                .contar(&Consulta::default())
                .expect("a biblioteca responde")
        }

        fn nomes_por_pasta(&self) -> BTreeMap<String, Vec<String>> {
            let leitor = self.leitor();
            let pastas = leitor.pastas().expect("a biblioteca responde");
            let caminho = |mut atual| {
                let mut partes = Vec::new();
                while let Some(pasta) = pastas.iter().find(|pasta| Some(pasta.id) == atual) {
                    partes.insert(0, pasta.nome.clone());
                    atual = pasta.mae;
                }
                partes.join("/")
            };
            let mut achados: BTreeMap<String, Vec<String>> = pastas
                .iter()
                .map(|pasta| (caminho(Some(pasta.id)), Vec::new()))
                .collect();
            let itens = leitor
                .identificadores(&Consulta::default())
                .expect("a biblioteca responde");
            for item in itens {
                let ficha = leitor.ficha(item).expect("o item existe");
                let onde = caminho(ficha.pastas.first().copied());
                achados.entry(onde).or_default().push(ficha.nome);
            }
            achados.values_mut().for_each(|nomes| nomes.sort());
            achados
        }
    }

    fn textos(nomes: &[&str]) -> Vec<String> {
        nomes.iter().map(|nome| (*nome).to_owned()).collect()
    }

    #[test]
    fn a_pasta_com_subpastas_mantem_a_organizacao() {
        let bancada = Bancada::nova();
        bancada.escrever("Aves/pega.txt");
        bancada.escrever("Aves/Pretas/corvo.txt");
        bancada.escrever("Aves/Pretas/Do norte/gralha.txt");
        bancada.escrever("Aves/.DS_Store");
        fs::create_dir(bancada.lugar.path().join("Aves/Vazia"))
            .expect("a pasta temporária aceita escrita");
        let solto = bancada.escrever("solto.txt");
        bancada.importar(&[bancada.lugar.path().join("Aves"), solto]);
        assert_eq!(
            bancada.nomes_por_pasta(),
            BTreeMap::from([
                (String::new(), textos(&["solto.txt"])),
                ("Aves".to_owned(), textos(&["pega.txt"])),
                ("Aves/Pretas".to_owned(), textos(&["corvo.txt"])),
                ("Aves/Pretas/Do norte".to_owned(), textos(&["gralha.txt"])),
                ("Aves/Vazia".to_owned(), Vec::new()),
            ])
        );
    }

    #[test]
    fn a_pasta_que_ja_existe_no_mesmo_lugar_recebe_os_novos() {
        let bancada = Bancada::nova();
        bancada.escrever("Aves/pega.txt");
        bancada.importar(&[bancada.lugar.path().join("Aves")]);
        fs::remove_file(bancada.lugar.path().join("Aves/pega.txt")).expect("o arquivo existe");
        bancada.escrever("Aves/corvo.txt");
        bancada.importar(&[bancada.lugar.path().join("Aves")]);
        assert_eq!(
            bancada.nomes_por_pasta(),
            BTreeMap::from([("Aves".to_owned(), textos(&["corvo.txt", "pega.txt"]))])
        );
    }

    #[test]
    fn com_um_destino_tudo_fica_dentro_dele() {
        let bancada = Bancada::nova();
        let solto = bancada.escrever("solto.txt");
        bancada.escrever("Aves/pega.txt");
        let destino = bancada
            .biblioteca()
            .criar_pasta("Viagem", None)
            .expect("a pasta é criada");
        let origens = [solto, bancada.lugar.path().join("Aves")];
        let mut importacao = Importacao::nova(bancada.biblioteca(), &origens, Some(destino))
            .expect("a biblioteca responde");
        importacao.avancar().expect("os arquivos entram");
        assert_eq!(
            bancada.nomes_por_pasta(),
            BTreeMap::from([
                ("Viagem".to_owned(), textos(&["solto.txt"])),
                ("Viagem/Aves".to_owned(), textos(&["pega.txt"])),
            ])
        );
    }

    #[test]
    fn parar_no_meio_mantem_o_que_ja_entrou() {
        let bancada = Bancada::nova();
        let quantos = ARQUIVOS_POR_PASSO * 3;
        let origens: Vec<PathBuf> = (0..quantos)
            .map(|numero| bancada.escrever(&format!("{numero}.txt")))
            .collect();
        let mut importacao = bancada.importacao(&origens);
        importacao.avancar().expect("os arquivos entram");
        assert_eq!(importacao.feitos(), ARQUIVOS_POR_PASSO);
        assert!(importacao.falta());
        drop(importacao);
        assert_eq!(bancada.quantos(), ARQUIVOS_POR_PASSO);
    }

    #[test]
    fn apagar_a_origem_depois_nao_afeta_o_item() {
        let bancada = Bancada::nova();
        let origem = bancada.escrever("pega.txt");
        bancada.importar(std::slice::from_ref(&origem));
        fs::remove_file(&origem).expect("o original continua no lugar dele");
        let leitor = bancada.leitor();
        let itens = leitor
            .identificadores(&Consulta::default())
            .expect("a biblioteca responde");
        let guardado = leitor.original(itens[0]).expect("o item tem original");
        assert_eq!(
            fs::read(guardado).expect("a cópia continua na biblioteca"),
            b"pega.txt"
        );
    }

    #[test]
    fn o_que_nao_abre_vira_falha_e_o_resto_entra() {
        let bancada = Bancada::nova();
        let sumiu = bancada.lugar.path().join("sumiu.txt");
        let origens = [sumiu.clone(), bancada.escrever("pega.txt")];
        let importacao = bancada.importar(&origens);
        assert_eq!(importacao.total(), 2);
        assert_eq!(importacao.guardados(), 1);
        let falharam: Vec<&Path> = importacao
            .falhas()
            .iter()
            .map(|falha| falha.caminho.as_path())
            .collect();
        assert_eq!(falharam, [sumiu.as_path()]);
    }

    #[test]
    fn a_pasta_sem_permissao_aparece_como_pasta() {
        let bancada = Bancada::nova();
        bancada.escrever("Aves/pega.txt");
        bancada.escrever("Aves/Fechada/corvo.txt");
        let fechada = bancada.lugar.path().join("Aves/Fechada");
        let permitir = |modo| {
            fs::set_permissions(&fechada, fs::Permissions::from_mode(modo))
                .expect("a pasta é deste usuário");
        };
        permitir(0o000);
        let importacao = bancada.importar(&[bancada.lugar.path().join("Aves")]);
        permitir(0o755);
        assert_eq!(importacao.guardados(), 1);
        let de_fora = importacao.de_fora();
        assert_eq!(de_fora.len(), 1);
        assert_eq!(de_fora[0].caminho, fechada);
        assert!(matches!(de_fora[0].motivo, Motivo::PastaFechada));
    }

    #[test]
    fn apagar_a_pasta_de_destino_no_meio_deixa_na_lista_o_que_nao_entrou() {
        let bancada = Bancada::nova();
        let destino = bancada
            .biblioteca()
            .criar_pasta("Viagem", None)
            .expect("a pasta é criada");
        let mut origens = vec![bancada.lugar.path().join("sumiu.txt")];
        origens.extend(
            (0..ARQUIVOS_POR_PASSO * 3).map(|numero| bancada.escrever(&format!("{numero}.txt"))),
        );
        let mut importacao = Importacao::nova(bancada.biblioteca(), &origens, Some(destino))
            .expect("a biblioteca responde");
        importacao.avancar().expect("os arquivos entram");
        bancada
            .biblioteca()
            .apagar_pasta(destino)
            .expect("a pasta existe");
        assert!(importacao.avancar().is_err());
        assert_eq!(importacao.guardados(), bancada.quantos());
        assert_eq!(
            importacao.guardados() + importacao.quantos_de_fora(),
            importacao.total()
        );
        let mut esperados = origens.split_off(ARQUIVOS_POR_PASSO * 2 + 1);
        esperados.insert(0, bancada.lugar.path().join("sumiu.txt"));
        assert_eq!(caminhos(importacao.de_fora()), esperados);
    }

    #[test]
    fn o_arquivo_que_encheu_o_disco_tambem_fica_na_lista() {
        let bancada = Bancada::nova();
        let origens = [bancada.escrever("pega.txt"), bancada.escrever("corvo.txt")];
        let mut importacao = bancada.importacao(&origens);
        let passo = importacao.pendentes.by_ref().collect();
        let cheio = || Err(Erro::DiscoCheio { faltam: 1 });
        let (prontos, _, impedimento) = importacao.separar(passo, vec![cheio(), cheio()]);
        assert!(prontos.is_empty());
        assert!(matches!(impedimento, Some(Erro::DiscoCheio { .. })));
        assert_eq!(importacao.quantos_de_fora(), 2);
        assert_eq!(caminhos(importacao.de_fora()), origens);
    }

    fn caminhos(de_fora: Vec<DeFora>) -> Vec<PathBuf> {
        de_fora.into_iter().map(|de_fora| de_fora.caminho).collect()
    }

    #[test]
    fn a_propria_biblioteca_nao_entra_nela_mesma() {
        let bancada = Bancada::nova();
        bancada.importar(&[bancada.escrever("pega.txt")]);
        bancada.importar(&[bancada.lugar.path().to_owned()]);
        assert_eq!(bancada.quantos(), 2);
    }

    #[test]
    fn o_arquivo_oculto_so_entra_quando_e_escolhido() {
        let bancada = Bancada::nova();
        let oculto = bancada.escrever("Aves/.anotado.txt");
        let aves = bancada.lugar.path().join("Aves");
        assert_eq!(bancada.importar(&[aves]).total(), 0);
        assert_eq!(bancada.importar(&[oculto]).total(), 1);
    }

    #[test]
    fn o_atalho_de_pasta_nao_faz_a_leitura_andar_em_circulos() {
        let bancada = Bancada::nova();
        bancada.escrever("Aves/pega.txt");
        let aves = bancada.lugar.path().join("Aves");
        std::os::unix::fs::symlink(&aves, aves.join("de novo")).expect("o atalho é criado");
        assert_eq!(bancada.importar(&[aves]).total(), 1);
    }

    #[test]
    fn sem_pasta_o_item_novo_passa_pela_entrada() {
        let bancada = Bancada::nova();
        bancada.importar(&[bancada.escrever("pega.txt")]);
        let sem_pasta = Consulta::default().com(Regra::SemPasta);
        assert_eq!(bancada.leitor().contar(&sem_pasta).ok(), Some(1));
    }
}
