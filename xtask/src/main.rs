use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const PASTAS_IGNORADAS: [&str; 3] = ["target", "terceiros", ".git"];

type Resultado<T> = Result<T, Box<dyn Error>>;

struct Comentario {
    linha: usize,
    texto: String,
}

fn main() -> ExitCode {
    let comando = std::env::args().nth(1).unwrap_or_default();
    match executar(&comando) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::FAILURE
        }
    }
}

fn executar(comando: &str) -> Resultado<()> {
    let fazer = match comando {
        "comentarios" => recusar_comentarios,
        "verificar" => verificar,
        _ => return Err("use: cargo xtask verificar | comentarios".into()),
    };
    let raiz = raiz()?;
    println!("conferindo {}, no commit {}", raiz.display(), commit(&raiz));
    fazer(&raiz)
}

fn raiz() -> Resultado<PathBuf> {
    let xtask = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .ok_or("rode com: cargo xtask verificar | comentarios")?;
    let raiz = xtask.parent().ok_or("o xtask não está em um projeto")?;
    Ok(raiz.to_path_buf())
}

fn commit(raiz: &Path) -> String {
    let descrito = Command::new("git")
        .args([
            "describe",
            "--always",
            "--exclude=*",
            "--dirty=, com mudanças ainda sem commit",
        ])
        .current_dir(raiz)
        .output();
    match descrito {
        Ok(saida) if saida.status.success() => {
            String::from_utf8_lossy(&saida.stdout).trim().to_owned()
        }
        _ => "desconhecido".to_owned(),
    }
}

fn verificar(raiz: &Path) -> Resultado<()> {
    recusar_comentarios(raiz)?;
    cargo(raiz, &["fmt", "--all", "--check"])?;
    cargo(
        raiz,
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    cargo(raiz, &["test", "--workspace"])
}

fn cargo(raiz: &Path, argumentos: &[&str]) -> Resultado<()> {
    println!("cargo {}", argumentos.join(" "));
    let situacao = Command::new("cargo")
        .args(argumentos)
        .current_dir(raiz)
        .status()?;
    if situacao.success() {
        Ok(())
    } else {
        Err(format!("falhou: cargo {}", argumentos.join(" ")).into())
    }
}

fn recusar_comentarios(raiz: &Path) -> Resultado<()> {
    let mut arquivos = Vec::new();
    listar_rust(raiz, &mut arquivos)?;
    let mut total = 0;
    for arquivo in &arquivos {
        for comentario in comentarios(&fs::read_to_string(arquivo)?) {
            total += 1;
            eprintln!(
                "{}:{}: {}",
                arquivo.display(),
                comentario.linha,
                comentario.texto
            );
        }
    }
    if total == 0 {
        Ok(())
    } else {
        Err(format!("{total} comentário(s) no código").into())
    }
}

fn listar_rust(pasta: &Path, arquivos: &mut Vec<PathBuf>) -> Resultado<()> {
    for entrada in fs::read_dir(pasta)? {
        let entrada = entrada?;
        let caminho = entrada.path();
        let nome = entrada.file_name();
        if entrada.file_type()?.is_dir() {
            if !PASTAS_IGNORADAS.iter().any(|ignorada| nome == *ignorada) {
                listar_rust(&caminho, arquivos)?;
            }
        } else if caminho.extension().is_some_and(|extensao| extensao == "rs") {
            arquivos.push(caminho);
        }
    }
    Ok(())
}

fn comentarios(codigo: &str) -> Vec<Comentario> {
    let bytes = codigo.as_bytes();
    let mut posicao = 0;
    let mut encontrados = Vec::new();
    while posicao < bytes.len() {
        let resto = &bytes[posicao..];
        let tamanho = match resto {
            [b'/', b'/', ..] => ate_o_fim_da_linha(resto),
            [b'/', b'*', ..] => bloco(resto),
            [b'"', ..] => texto_entre(resto, b'"'),
            [b'\'', ..] => letra_ou_tempo_de_vida(resto),
            [b'r', b'"' | b'#', ..] => texto_cru(resto),
            _ => 1,
        };
        if resto.starts_with(b"//") || resto.starts_with(b"/*") {
            encontrados.push(Comentario {
                linha: codigo[..posicao].matches('\n').count() + 1,
                texto: codigo[posicao..posicao + tamanho]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            });
        }
        posicao += tamanho;
    }
    encontrados
}

fn ate_o_fim_da_linha(resto: &[u8]) -> usize {
    resto
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(resto.len())
}

fn bloco(resto: &[u8]) -> usize {
    let mut profundidade = 0;
    let mut posicao = 0;
    while posicao < resto.len() {
        if resto[posicao..].starts_with(b"/*") {
            profundidade += 1;
            posicao += 2;
        } else if resto[posicao..].starts_with(b"*/") {
            profundidade -= 1;
            posicao += 2;
            if profundidade == 0 {
                return posicao;
            }
        } else {
            posicao += 1;
        }
    }
    resto.len()
}

fn texto_entre(resto: &[u8], aspas: u8) -> usize {
    let mut posicao = 1;
    while posicao < resto.len() {
        match resto[posicao] {
            b'\\' => posicao += 2,
            byte if byte == aspas => return posicao + 1,
            _ => posicao += 1,
        }
    }
    resto.len()
}

fn letra_ou_tempo_de_vida(resto: &[u8]) -> usize {
    if resto.get(1) == Some(&b'\\') {
        return texto_entre(resto, b'\'');
    }
    let maior_letra = resto.len().min(6);
    (2..maior_letra)
        .find(|posicao| resto[*posicao] == b'\'')
        .filter(|fim| std::str::from_utf8(&resto[1..*fim]).is_ok_and(|s| s.chars().count() == 1))
        .map_or(1, |fim| fim + 1)
}

fn texto_cru(resto: &[u8]) -> usize {
    let cercas = resto[1..].iter().take_while(|byte| **byte == b'#').count();
    if resto.get(1 + cercas) != Some(&b'"') {
        return 1;
    }
    let inicio = cercas + 2;
    let mut fecho = vec![b'"'];
    fecho.resize(cercas + 1, b'#');
    resto[inicio..]
        .windows(fecho.len())
        .position(|janela| janela == fecho)
        .map_or(resto.len(), |fim| inicio + fim + fecho.len())
}

#[cfg(test)]
mod testes {
    use super::comentarios;

    fn linhas(codigo: &str) -> Vec<usize> {
        comentarios(codigo).iter().map(|c| c.linha).collect()
    }

    #[test]
    fn encontra_os_quatro_tipos_de_comentario() {
        let codigo = "//! a\n/// b\nfn f() {}\n// c\nfn g() { /* d */ }\n";
        assert_eq!(linhas(codigo), [1, 2, 4, 5]);
    }

    #[test]
    fn endereco_dentro_de_texto_nao_e_comentario() {
        let codigo = "const A: &str = \"https://exemplo.com\";\nconst B: &str = r#\"/* x */\"#;\n";
        assert!(linhas(codigo).is_empty());
    }

    #[test]
    fn documentacao_em_arquivo_separado_e_aceita() {
        let codigo = "#[doc = include_str!(\"../a.md\")]\npub fn f() {}\n";
        assert!(linhas(codigo).is_empty());
    }

    #[test]
    fn letras_e_tempos_de_vida_nao_confundem_a_leitura() {
        let codigo = "fn f<'a>(x: &'a str) -> char { '\"' }\nconst B: char = '\\'';\nconst E: char = 'é';\n// aqui\n";
        assert_eq!(linhas(codigo), [4]);
    }

    #[test]
    fn bloco_dentro_de_bloco_conta_uma_vez() {
        let codigo = "/* a /* b */ c */\nfn f() {}\n// d\n";
        assert_eq!(linhas(codigo), [1, 3]);
    }
}
