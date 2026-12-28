use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const IGNORED_FOLDERS: [&str; 3] = ["target", "third-party", ".git"];

type TaskResult<T> = Result<T, Box<dyn Error>>;

struct Comment {
    line: usize,
    text: String,
}

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    match run(&command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &str) -> TaskResult<()> {
    let task = match command {
        "comments" => reject_comments,
        "verify" => verify,
        _ => return Err("usage: cargo xtask verify | comments".into()),
    };
    let root = root()?;
    println!("checking {}, at commit {}", root.display(), commit(&root));
    task(&root)
}

fn root() -> TaskResult<PathBuf> {
    let xtask = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .ok_or("run it with: cargo xtask verify | comments")?;
    let root = xtask.parent().ok_or("xtask is not inside a project")?;
    Ok(root.to_path_buf())
}

fn commit(root: &Path) -> String {
    let described = Command::new("git")
        .args([
            "describe",
            "--always",
            "--exclude=*",
            "--dirty=, with changes not committed yet",
        ])
        .current_dir(root)
        .output();
    match described {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }
        _ => "unknown".to_owned(),
    }
}

fn verify(root: &Path) -> TaskResult<()> {
    reject_comments(root)?;
    cargo(root, &["fmt", "--all", "--check"])?;
    cargo(
        root,
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    cargo(root, &["test", "--workspace"])
}

fn cargo(root: &Path, arguments: &[&str]) -> TaskResult<()> {
    println!("cargo {}", arguments.join(" "));
    let status = Command::new("cargo")
        .args(arguments)
        .current_dir(root)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("failed: cargo {}", arguments.join(" ")).into())
    }
}

fn reject_comments(root: &Path) -> TaskResult<()> {
    let mut files = Vec::new();
    add_rust_files(root, &mut files)?;
    let mut total = 0;
    for file in &files {
        for comment in comments(&fs::read_to_string(file)?) {
            total += 1;
            eprintln!(
                "{}:{}: {}",
                file.display(),
                comment.line,
                comment.text
            );
        }
    }
    if total == 0 {
        Ok(())
    } else {
        Err(format!("{total} comment(s) in the code").into())
    }
}

fn add_rust_files(folder: &Path, files: &mut Vec<PathBuf>) -> TaskResult<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if entry.file_type()?.is_dir() {
            if !IGNORED_FOLDERS.iter().any(|ignored| name == *ignored) {
                add_rust_files(&path, files)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn comments(code: &str) -> Vec<Comment> {
    let bytes = code.as_bytes();
    let mut position = 0;
    let mut found = Vec::new();
    while position < bytes.len() {
        let rest = &bytes[position..];
        let length = match rest {
            [b'/', b'/', ..] => to_the_end_of_the_line(rest),
            [b'/', b'*', ..] => block(rest),
            [b'"', ..] => text_between(rest, b'"'),
            [b'\'', ..] => letter_or_lifetime(rest),
            [b'r', b'"' | b'#', ..] => raw_text(rest),
            _ => 1,
        };
        if rest.starts_with(b"//") || rest.starts_with(b"/*") {
            found.push(Comment {
                line: code[..position].matches('\n').count() + 1,
                text: code[position..position + length]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            });
        }
        position += length;
    }
    found
}

fn to_the_end_of_the_line(rest: &[u8]) -> usize {
    rest
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(rest.len())
}

fn block(rest: &[u8]) -> usize {
    let mut depth = 0;
    let mut position = 0;
    while position < rest.len() {
        if rest[position..].starts_with(b"/*") {
            depth += 1;
            position += 2;
        } else if rest[position..].starts_with(b"*/") {
            depth -= 1;
            position += 2;
            if depth == 0 {
                return position;
            }
        } else {
            position += 1;
        }
    }
    rest.len()
}

fn text_between(rest: &[u8], quote: u8) -> usize {
    let mut position = 1;
    while position < rest.len() {
        match rest[position] {
            b'\\' => position += 2,
            byte if byte == quote => return position + 1,
            _ => position += 1,
        }
    }
    rest.len()
}

fn letter_or_lifetime(rest: &[u8]) -> usize {
    if rest.get(1) == Some(&b'\\') {
        return text_between(rest, b'\'');
    }
    let longest_letter = rest.len().min(6);
    (2..longest_letter)
        .find(|position| rest[*position] == b'\'')
        .filter(|end| std::str::from_utf8(&rest[1..*end]).is_ok_and(|s| s.chars().count() == 1))
        .map_or(1, |end| end + 1)
}

fn raw_text(rest: &[u8]) -> usize {
    let hashes = rest[1..].iter().take_while(|byte| **byte == b'#').count();
    if rest.get(1 + hashes) != Some(&b'"') {
        return 1;
    }
    let start = hashes + 2;
    let mut closing = vec![b'"'];
    closing.resize(hashes + 1, b'#');
    rest[start..]
        .windows(closing.len())
        .position(|window| window == closing)
        .map_or(rest.len(), |end| start + end + closing.len())
}

#[cfg(test)]
mod tests {
    use super::comments;

    fn lines(code: &str) -> Vec<usize> {
        comments(code).iter().map(|comment| comment.line).collect()
    }

    #[test]
    fn finds_the_four_kinds_of_comment() {
        let code = "//! a\n/// b\nfn f() {}\n// c\nfn g() { /* d */ }\n";
        assert_eq!(lines(code), [1, 2, 4, 5]);
    }

    #[test]
    fn an_address_inside_text_is_not_a_comment() {
        let code = "const A: &str = \"https://example.com\";\nconst B: &str = r#\"/* x */\"#;\n";
        assert!(lines(code).is_empty());
    }

    #[test]
    fn documentation_in_a_separate_file_is_accepted() {
        let code = "#[doc = include_str!(\"../a.md\")]\npub fn f() {}\n";
        assert!(lines(code).is_empty());
    }

    #[test]
    fn letters_and_lifetimes_do_not_confuse_the_reading() {
        let code = "fn f<'a>(x: &'a str) -> char { '\"' }\nconst B: char = '\\'';\nconst E: char = 'é';\n// here\n";
        assert_eq!(lines(code), [4]);
    }

    #[test]
    fn a_block_inside_a_block_counts_once() {
        let code = "/* a /* b */ c */\nfn f() {}\n// d\n";
        assert_eq!(lines(code), [1, 3]);
    }
}
