use std::env;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CODE_FILE_THRESHOLD: usize = 15;
const MAX_SCAN_DEPTH: usize = 10;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    "out",
    "venv",
    ".venv",
    "__pycache__",
    "library",
    "temp",
    "obj",
    "bin",
    "logs",
    "packages",
    "graphify-out",
    ".dart_tool",
    ".gradle",
    ".idea",
    ".vscode",
    ".agents",
    "vendor",
    "coverage",
    "datasets",
    "dataset",
    "raw",
    "media",
    "videos",
    "images",
];

const CODE_EXTS: &[&str] = &[
    "py", "js", "jsx", "ts", "tsx", "mjs", "cjs", "rs", "go", "cs", "c", "h", "cc", "cpp",
    "hpp", "java", "kt", "swift", "rb", "php", "lua", "dart", "sh", "bash", "ps1", "sql",
    "scala", "ex", "exs", "zig", "jl", "m", "mm", "groovy", "f90", "v",
];

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// Parses a JSON string literal starting at `bytes[start] == b'"'`,
/// returning `(unescaped_string, index_after_closing_quote)`.
fn parse_json_string(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                let esc = *bytes.get(i)?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hex = std::str::from_utf8(bytes.get(i + 1..i + 5)?).ok()?;
                        let code = u32::from_str_radix(hex, 16).ok()?;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                        i += 4;
                    }
                    other => out.push(other as char),
                }
                i += 1;
            }
            _ => {
                let s = std::str::from_utf8(&bytes[i..]).ok()?;
                let ch = s.chars().next()?;
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

/// Extracts the first string element of the top-level `"workspacePaths"` array.
fn extract_first_workspace_path(json: &str) -> Option<String> {
    let bytes = json.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'"' => {
                let (key, next_i) = parse_json_string(bytes, i)?;
                i = next_i;
                if depth == 1 && key == "workspacePaths" {
                    let colon = skip_ws(bytes, i);
                    if bytes.get(colon) == Some(&b':') {
                        let arr = skip_ws(bytes, colon + 1);
                        if bytes.get(arr) == Some(&b'[') {
                            let elem = skip_ws(bytes, arr + 1);
                            if bytes.get(elem) == Some(&b'"') {
                                let (val, _) = parse_json_string(bytes, elem)?;
                                if !val.is_empty() {
                                    return Some(val);
                                }
                            }
                            return None;
                        }
                    }
                }
            }
            _ => i += 1,
        }
    }
    None
}

fn is_ignored_dir(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    IGNORED_DIRS.iter().any(|&d| d == lower)
}

fn is_code_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            CODE_EXTS.iter().any(|&c| c == lower)
        })
        .unwrap_or(false)
}

/// Iterative DFS with depth cap and early exit at `threshold` code files.
/// Never follows symlinks.
fn has_at_least_code_files(root: &Path, threshold: usize) -> bool {
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut count = 0usize;

    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_SCAN_DEPTH {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if depth < MAX_SCAN_DEPTH {
                    if let Some(name) = entry.file_name().to_str() {
                        if !is_ignored_dir(name) {
                            stack.push((entry.path(), depth + 1));
                        }
                    }
                }
            } else if ft.is_file() && is_code_file(&entry.path()) {
                count += 1;
                if count >= threshold {
                    return true;
                }
            }
        }
    }
    false
}

fn is_home_dir(path: &Path) -> bool {
    let norm_ws = path
        .to_string_lossy()
        .trim_end_matches(&['\\', '/'][..])
        .to_ascii_lowercase();
    for key in ["USERPROFILE", "HOME"] {
        if let Ok(home) = env::var(key) {
            let norm_home = home
                .trim_end_matches(&['\\', '/'][..])
                .to_ascii_lowercase();
            if !norm_home.is_empty() && norm_ws == norm_home {
                return true;
            }
        }
    }
    false
}

fn resolve_graphify_exe() -> PathBuf {
    let exe_name = if cfg!(windows) { "graphify.exe" } else { "graphify" };
    for key in ["USERPROFILE", "HOME"] {
        if let Ok(home) = env::var(key) {
            let local_exe = PathBuf::from(home).join(".local").join("bin").join(exe_name);
            if local_exe.is_file() {
                return local_exe;
            }
        }
    }
    PathBuf::from("graphify")
}

fn run_graphify_update(ws: &Path) {
    let graphify = resolve_graphify_exe();
    let res = Command::new(&graphify)
        .args(["update", "."])
        .current_dir(ws)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if matches!(res, Err(ref e) if e.kind() == ErrorKind::NotFound) {
        let _ = Command::new("uvx")
            .args(["--from", "graphifyy", "graphify", "update", "."])
            .current_dir(ws)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn run_hook() {
    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        return;
    }
    let Some(ws_str) = extract_first_workspace_path(&input) else {
        return;
    };
    let ws = PathBuf::from(&ws_str);
    if !ws.is_dir() || is_home_dir(&ws) {
        return;
    }
    if ws.join("graphify-out").join("graph.json").exists() {
        return;
    }
    if !has_at_least_code_files(&ws, CODE_FILE_THRESHOLD) {
        return;
    }

    run_graphify_update(&ws);
}

fn main() {
    run_hook();
    println!("{{}}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parse_workspace_paths() {
        let s1 = r#"{"conversationId":"1","workspacePaths":["C:\\proj\\my app","D:\\other"],"hookEventName":"PreInvocation"}"#;
        assert_eq!(extract_first_workspace_path(s1).as_deref(), Some(r"C:\proj\my app"));

        let s2 = r#"{"workspacePaths":[],"hookEventName":"PreInvocation"}"#;
        assert_eq!(extract_first_workspace_path(s2), None);

        let s3 = r#"{"lastUserInput":"\"workspacePaths\":[\"C:\\fake\"]","hookEventName":"PreInvocation"}"#;
        assert_eq!(extract_first_workspace_path(s3), None);

        let s4 = r#"{"hookEventName":"PreInvocation"}"#;
        assert_eq!(extract_first_workspace_path(s4), None);
    }

    #[test]
    fn counts_code_files_and_skips_media_and_ignored_dirs() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("auto_graph_test_{uniq}"));
        let nm = root.join("node_modules");
        let media = root.join("datasets");
        fs::create_dir_all(&nm).unwrap();
        fs::create_dir_all(&media).unwrap();

        for i in 0..14 {
            fs::write(root.join(format!("m{i}.py")), "def f():\n    return 1\n").unwrap();
        }
        for i in 0..5 {
            fs::write(root.join(format!("clip{i}.mp4")), "raw").unwrap();
            fs::write(media.join(format!("img{i}.png")), "raw").unwrap();
            fs::write(media.join(format!("ignored{i}.py")), "x = 1").unwrap();
        }
        for i in 0..10 {
            fs::write(nm.join(format!("dep{i}.py")), "x = 1").unwrap();
        }

        assert!(!has_at_least_code_files(&root, 15));

        fs::write(root.join("m14.py"), "def g():\n    return 2\n").unwrap();
        assert!(has_at_least_code_files(&root, 15));

        let _ = fs::remove_dir_all(&root);
    }
}
