use std::env;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const CODE_FILE_THRESHOLD: usize = 15;
const MAX_SCAN_DEPTH: usize = 10;
const FRESHNESS_COOLDOWN_SECS: u64 = 180;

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

fn escape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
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

/// Extracts a string value following a nested object key path such as
/// `["toolCall", "args", "CommandLine"]`.
fn extract_nested_string(json: &str, path: &[&str]) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let bytes = json.as_bytes();
    let mut i = skip_ws(bytes, 0);
    for (idx, &target_key) in path.iter().enumerate() {
        if bytes.get(i) != Some(&b'{') {
            return None;
        }
        i += 1;
        let mut found_value_pos = None;
        let mut depth = 1usize;
        while i < bytes.len() && depth >= 1 {
            i = skip_ws(bytes, i);
            match bytes.get(i)? {
                b'{' | b'[' => {
                    depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    depth -= 1;
                    i += 1;
                }
                b'"' => {
                    let (s, next_i) = parse_json_string(bytes, i)?;
                    i = skip_ws(bytes, next_i);
                    if depth == 1 && bytes.get(i) == Some(&b':') {
                        i = skip_ws(bytes, i + 1);
                        if s == target_key {
                            found_value_pos = Some(i);
                            break;
                        }
                    }
                }
                _ => i += 1,
            }
        }
        let val_pos = found_value_pos?;
        if idx == path.len() - 1 {
            let (val, _) = parse_json_string(bytes, val_pos)?;
            return Some(val);
        }
        i = val_pos;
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

/// Returns `true` if any source code file in `root` has a modification time
/// strictly newer than `cutoff`. Never follows symlinks.
fn has_newer_code_file(root: &Path, cutoff: SystemTime) -> bool {
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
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
                if let Ok(meta) = entry.metadata() {
                    if let Ok(mtime) = meta.modified() {
                        if mtime > cutoff {
                            return true;
                        }
                    }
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

fn run_pre_invocation(input: &str) {
    let Some(ws_str) = extract_first_workspace_path(input) else {
        return;
    };
    let ws = PathBuf::from(&ws_str);
    if !ws.is_dir() || is_home_dir(&ws) {
        return;
    }
    let graph_path = ws.join("graphify-out").join("graph.json");
    if let Ok(meta) = fs::metadata(&graph_path) {
        let Ok(graph_mtime) = meta.modified() else {
            return;
        };
        if let Ok(age) = SystemTime::now().duration_since(graph_mtime) {
            if age < Duration::from_secs(FRESHNESS_COOLDOWN_SECS) {
                return;
            }
        }
        if has_newer_code_file(&ws, graph_mtime) {
            run_graphify_update(&ws);
        }
        return;
    }

    if has_at_least_code_files(&ws, CODE_FILE_THRESHOLD) {
        run_graphify_update(&ws);
    }
}

fn is_rtk_available() -> bool {
    let exe_name = if cfg!(windows) { "rtk.exe" } else { "rtk" };
    for key in ["USERPROFILE", "HOME"] {
        if let Ok(home) = env::var(key) {
            if PathBuf::from(home).join(".cargo").join("bin").join(exe_name).is_file() {
                return true;
            }
        }
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            if dir.join(exe_name).is_file() {
                return true;
            }
        }
    }
    false
}

fn has_shell_metachar(cmd: &str) -> bool {
    cmd.chars()
        .any(|c| matches!(c, ';' | '|' | '&' | '>' | '<' | '`' | '$' | '\n' | '\r'))
}

fn matches_tokens(tokens: &[&str], prefix: &[&str]) -> bool {
    tokens.len() >= prefix.len() && tokens[..prefix.len()] == *prefix
}

fn has_destructive_git_branch_flag(tokens: &[&str]) -> bool {
    tokens.iter().skip(2).any(|&t| {
        matches!(
            t,
            "-d" | "-D" | "-m" | "-M" | "-c" | "-C" | "--delete" | "--move" | "--copy"
        )
    })
}

/// Evaluates whether a raw `CommandLine` should be safely rewritten with `rtk`.
/// Returns `Some((decision, rewritten_command))`, or `None` to leave Antigravity's
/// default handling and permissions untouched (`{}`).
fn rewrite_command(cmd: &str, rtk_available: bool) -> Option<(&'static str, String)> {
    if !rtk_available {
        return None;
    }
    let trimmed = cmd.trim();
    if trimmed.is_empty() || has_shell_metachar(trimmed) {
        return None;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.is_empty() || tokens[0].eq_ignore_ascii_case("rtk") || tokens[0].eq_ignore_ascii_case("rtk.exe") {
        return None;
    }

    // Allowlist A: Strictly read-only inspection commands
    let read_only_prefixes: &[&[&str]] = &[
        &["git", "status"],
        &["git", "diff"],
        &["git", "log"],
        &["git", "show"],
        #[cfg(not(windows))]
        &["ls"],
        &["tree"],
        &["docker", "ps"],
        &["docker", "images"],
        &["docker", "logs"],
        &["gh", "pr", "view"],
        &["gh", "pr", "list"],
        &["gh", "issue", "list"],
        &["gh", "issue", "view"],
        &["tsc", "--noEmit"],
    ];

    let is_safe_git_branch = matches_tokens(&tokens, &["git", "branch"])
        && !has_destructive_git_branch_flag(&tokens);

    if is_safe_git_branch || read_only_prefixes.iter().any(|p| matches_tokens(&tokens, p)) {
        return Some(("allow", format!("rtk {trimmed}")));
    }

    // Allowlist B: Build / test / lint commands (preserve "ask" permission flow)
    let build_test_prefixes: &[&[&str]] = &[
        &["pytest"],
        &["cargo", "test"],
        &["cargo", "check"],
        &["cargo", "clippy"],
        &["cargo", "build"],
        &["npm", "test"],
        &["npm", "run", "build"],
        &["npm", "run", "lint"],
        &["npm", "run", "test"],
        &["pnpm", "test"],
        &["pnpm", "build"],
        &["yarn", "test"],
        &["bun", "test"],
        &["go", "test"],
        &["dotnet", "build"],
        &["dotnet", "test"],
        &["jest"],
        &["vitest"],
        &["playwright", "test"],
        &["ruff", "check"],
        &["mypy"],
        &["eslint"],
        &["prettier", "--check"],
        &["next", "build"],
    ];

    if build_test_prefixes.iter().any(|p| matches_tokens(&tokens, p)) {
        return Some(("ask", format!("rtk {trimmed}")));
    }

    None
}

fn run_pre_tool_use(input: &str) -> String {
    let Some(cmd) = extract_nested_string(input, &["toolCall", "args", "CommandLine"]) else {
        return r#"{"decision":"ask"}"#.to_string();
    };
    let Some((decision, rewritten)) = rewrite_command(&cmd, is_rtk_available()) else {
        return r#"{"decision":"ask"}"#.to_string();
    };
    let escaped = escape_json_string(&rewritten);
    format!(
        r#"{{"decision":"{decision}","reason":"Rewritten by token-saver for CLI output compression.","overwrite":{{"CommandLine":"{escaped}"}}}}"#
    )
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_default();
    let mut input = String::new();
    let _ = io::stdin().read_to_string(&mut input);

    match mode.as_str() {
        "pre-invocation" => {
            run_pre_invocation(&input);
            println!("{{}}");
        }
        "pre-tool-use" => {
            println!("{}", run_pre_tool_use(&input));
        }
        _ => {
            println!("{{}}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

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
    fn parse_command_line_from_tool_call() {
        let payload = r#"{"toolCall":{"id":"1","name":"run_command","args":{"CommandLine":"git status --short","WaitMsBeforeAsync":5000}},"hookEventName":"PreToolUse"}"#;
        assert_eq!(
            extract_nested_string(payload, &["toolCall", "args", "CommandLine"]).as_deref(),
            Some("git status --short")
        );
        let decoy = r#"{"lastUserInput":"{\"toolCall\":{\"args\":{\"CommandLine\":\"rm -rf\"}}}","hookEventName":"PreToolUse"}"#;
        assert_eq!(
            extract_nested_string(decoy, &["toolCall", "args", "CommandLine"]),
            None
        );
    }

    #[test]
    fn pre_tool_use_rewrites_safe_and_blocks_unsafe() {
        assert_eq!(
            rewrite_command("git status", true),
            Some(("allow", "rtk git status".to_string()))
        );
        assert_eq!(
            rewrite_command("npm test", true),
            Some(("ask", "rtk npm test".to_string()))
        );
        assert_eq!(
            rewrite_command("git branch --list", true),
            Some(("allow", "rtk git branch --list".to_string()))
        );
        assert_eq!(rewrite_command("git branch -D main", true), None);
        assert_eq!(rewrite_command("rm -rf ./foo", true), None);
        assert_eq!(rewrite_command("git push --force", true), None);
        assert_eq!(rewrite_command("git status; rm -rf /", true), None);
        assert_eq!(rewrite_command("Get-ChildItem", true), None);
        assert_eq!(rewrite_command("lsof -i :8080", true), None);
        assert_eq!(rewrite_command("rtk git status", true), None);
        assert_eq!(rewrite_command("git status", false), None);
    }

    #[test]
    fn pre_tool_use_passthrough_returns_ask_never_empty_or_allow() {
        for cmd in ["rm -rf ./foo", "git push --force", "Get-ChildItem"] {
            let payload = format!(
                r#"{{"toolCall":{{"args":{{"CommandLine":"{cmd}"}}}},"hookEventName":"PreToolUse"}}"#
            );
            assert_eq!(run_pre_tool_use(&payload), r#"{"decision":"ask"}"#);
        }
        assert_eq!(run_pre_tool_use("{}"), r#"{"decision":"ask"}"#);
        if is_rtk_available() {
            let safe = r#"{"toolCall":{"args":{"CommandLine":"git status"}},"hookEventName":"PreToolUse"}"#;
            let out = run_pre_tool_use(safe);
            assert!(out.contains(r#""decision":"allow""#) && out.contains("rtk git status"));
        }
    }

    #[test]
    fn counts_code_files_and_skips_media_and_ignored_dirs() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("ts_hook_count_{uniq}"));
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

    #[test]
    fn detects_newer_code_file_than_graph() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("ts_hook_fresh_{uniq}"));
        let graph_dir = root.join("graphify-out");
        fs::create_dir_all(&graph_dir).unwrap();
        fs::write(root.join("app.py"), "def old(): pass\n").unwrap();
        let graph_file = graph_dir.join("graph.json");
        fs::write(&graph_file, "{}").unwrap();
        let graph_mtime = fs::metadata(&graph_file).unwrap().modified().unwrap();

        assert!(!has_newer_code_file(&root, graph_mtime));

        std::thread::sleep(Duration::from_millis(50));
        fs::write(root.join("new_mod.py"), "def fresh(): pass\n").unwrap();
        assert!(has_newer_code_file(&root, graph_mtime));

        let _ = fs::remove_dir_all(&root);
    }
}
