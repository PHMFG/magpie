use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TEST_FOLDER: &str = env!("CARGO_TARGET_TMPDIR");

fn project(name: &str, code: &str) -> PathBuf {
    let project = Path::new(TEST_FOLDER).join(name);
    fs::create_dir_all(project.join("xtask")).expect("the test folder accepts writes");
    fs::write(project.join("code.rs"), code).expect("the test folder accepts writes");
    project
}

fn check_comments(project: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("comments")
        .env("CARGO_MANIFEST_DIR", project.join("xtask"))
        .output()
        .expect("xtask runs")
}

#[test]
fn checks_the_folder_it_was_called_from_and_not_the_one_it_was_built_from() {
    let other = project("with-comment", "// here\n");
    let output = check_comments(&other);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(errors.contains("code.rs:1: // here"), "{errors}");
}

#[test]
fn says_the_folder_and_the_commit_at_the_start() {
    let other = project("no-comment", "fn f() {}\n");
    let output = check_comments(&other);
    let said = String::from_utf8_lossy(&output.stdout);
    let beginning = format!("checking {}, at commit ", other.display());
    assert!(output.status.success());
    assert!(said.starts_with(&beginning), "{said}");
}

#[test]
fn without_cargo_says_how_to_run_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("comments")
        .env_remove("CARGO_MANIFEST_DIR")
        .output()
        .expect("xtask runs");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(errors.contains("run it with: cargo xtask"), "{errors}");
}
