use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PASTA_DE_TESTE: &str = env!("CARGO_TARGET_TMPDIR");

fn projeto(nome: &str, codigo: &str) -> PathBuf {
    let projeto = Path::new(PASTA_DE_TESTE).join(nome);
    fs::create_dir_all(projeto.join("xtask")).expect("a pasta de teste aceita escrita");
    fs::write(projeto.join("codigo.rs"), codigo).expect("a pasta de teste aceita escrita");
    projeto
}

fn conferir(projeto: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("comentarios")
        .env("CARGO_MANIFEST_DIR", projeto.join("xtask"))
        .output()
        .expect("o xtask roda")
}

#[test]
fn confere_a_pasta_de_onde_foi_chamado_e_nao_a_de_onde_foi_montado() {
    let outra = projeto("com-comentario", "// aqui\n");
    let saida = conferir(&outra);
    let erros = String::from_utf8_lossy(&saida.stderr);
    assert!(!saida.status.success());
    assert!(erros.contains("codigo.rs:1: // aqui"), "{erros}");
}

#[test]
fn diz_no_comeco_a_pasta_e_o_commit() {
    let outra = projeto("sem-comentario", "fn f() {}\n");
    let saida = conferir(&outra);
    let dito = String::from_utf8_lossy(&saida.stdout);
    let comeco = format!("conferindo {}, no commit ", outra.display());
    assert!(saida.status.success());
    assert!(dito.starts_with(&comeco), "{dito}");
}

#[test]
fn sem_o_cargo_explica_como_rodar() {
    let saida = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("comentarios")
        .env_remove("CARGO_MANIFEST_DIR")
        .output()
        .expect("o xtask roda");
    let erros = String::from_utf8_lossy(&saida.stderr);
    assert!(!saida.status.success());
    assert!(erros.contains("rode com: cargo xtask"), "{erros}");
}
