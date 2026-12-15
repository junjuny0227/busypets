//! Question 9 probe: enclosing-function lookup (tree-sitter) and merge-tree on uncommitted changes.
//!
//! conflict enclosing <file> <a-b>        -> `<name> <start>-<end>` | `none` | `unsupported` (1-based lines)
//! conflict check <fixture>               -> runs every `expect:` case from the first line, PASS/FAIL
//! conflict merge <worktree A> <worktree B>

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use tree_sitter::{Language, Node, Parser};

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Rust,
    Ts,
    Tsx,
    Js,
    Python,
    Go,
}

fn lang_for(path: &Path) -> Option<Lang> {
    Some(match path.extension()?.to_str()? {
        "rs" => Lang::Rust,
        "ts" => Lang::Ts,
        "tsx" => Lang::Tsx,
        "js" | "jsx" | "mjs" | "cjs" => Lang::Js,
        "py" => Lang::Python,
        "go" => Lang::Go,
        _ => return None,
    })
}

fn language(l: Lang) -> Language {
    match l {
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::Ts => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Lang::Js => tree_sitter_javascript::LANGUAGE.into(),
        Lang::Python => tree_sitter_python::LANGUAGE.into(),
        Lang::Go => tree_sitter_go::LANGUAGE.into(),
    }
}

fn text<'a>(n: Node, src: &'a [u8]) -> &'a str {
    n.utf8_text(src).unwrap_or("")
}

/// Name of a function-like node, or None for anonymous ones (closures, lambdas, callbacks).
fn func_name(n: Node, l: Lang, src: &[u8]) -> Option<String> {
    let field = |node: Node, f: &str| node.child_by_field_name(f).map(|c| text(c, src).to_string());
    match (l, n.kind()) {
        (Lang::Rust, "function_item") => {
            let name = field(n, "name")?;
            // fn directly inside `impl X { .. }` -> X::name
            let ty = n.parent().and_then(|p| p.parent()).filter(|c| c.kind() == "impl_item" || c.kind() == "trait_item");
            Some(match ty {
                Some(c) => {
                    let t = field(c, "type").or_else(|| field(c, "name")).unwrap_or_default();
                    format!("{}::{}", t.split('<').next().unwrap_or("").trim(), name)
                }
                None => name,
            })
        }
        (Lang::Python, "function_definition") => {
            let name = field(n, "name")?;
            let mut p = n.parent()?;
            if p.kind() == "decorated_definition" {
                p = p.parent()?;
            }
            match p.parent().filter(|c| c.kind() == "class_definition") {
                Some(c) => Some(format!("{}.{}", field(c, "name")?, name)),
                None => Some(name),
            }
        }
        (Lang::Go, "function_declaration") => field(n, "name"),
        (Lang::Go, "method_declaration") => {
            let name = field(n, "name")?;
            let recv = n.child_by_field_name("receiver")?;
            let t = text(recv, src).trim_matches(|c| c == '(' || c == ')');
            let t = t.split_whitespace().last().unwrap_or("").trim_start_matches('*');
            Some(format!("{}.{}", t.split('[').next().unwrap_or(t), name))
        }
        (Lang::Ts | Lang::Tsx | Lang::Js, "function_declaration" | "generator_function_declaration") => field(n, "name"),
        (Lang::Ts | Lang::Tsx | Lang::Js, "method_definition") => {
            let name = field(n, "name")?;
            match n.parent().and_then(|p| p.parent()).filter(|c| c.kind().contains("class")) {
                Some(c) => match field(c, "name") {
                    Some(cn) => Some(format!("{cn}.{name}")),
                    None => Some(name),
                },
                None => Some(name),
            }
        }
        // `const f = () => {}`, `{ f: function () {} }`, `class A { f = () => {} }` take the binding name.
        (Lang::Ts | Lang::Tsx | Lang::Js, "arrow_function" | "function_expression" | "function" | "generator_function") => {
            let p = n.parent()?;
            match p.kind() {
                "variable_declarator" => field(p, "name"),
                "pair" => field(p, "key"),
                "public_field_definition" | "field_definition" => field(p, "name").or_else(|| field(p, "property")),
                "assignment_expression" => field(p, "left"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Deepest named function overlapping [a, b] (1-based, inclusive). Anonymous functions are skipped
/// but still descended into, so an anonymous closure reports its enclosing named function.
fn find<'t>(n: Node<'t>, l: Lang, src: &[u8], a: usize, b: usize, depth: usize, best: &mut Option<(usize, String, usize, usize)>) {
    let (s, e) = (n.start_position().row + 1, n.end_position().row + 1);
    if e < a || s > b {
        return;
    }
    if let Some(name) = func_name(n, l, src) {
        if best.as_ref().is_none_or(|(d, ..)| depth > *d) {
            *best = Some((depth, name, s, e));
        }
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        find(ch, l, src, a, b, depth + 1, best);
    }
}

fn enclosing(path: &Path, a: usize, b: usize) -> Result<String, String> {
    let Some(l) = lang_for(path) else { return Ok("unsupported".into()) };
    let src = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut p = Parser::new();
    p.set_language(&language(l)).map_err(|e| e.to_string())?;
    let tree = p.parse(&src, None).ok_or("parse failed")?;
    let mut best = None;
    find(tree.root_node(), l, &src, a, b, 0, &mut best);
    Ok(match best {
        Some((_, name, s, e)) => format!("{name} {s}-{e}"),
        None => "none".into(),
    })
}

fn parse_range(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn check(path: &Path) -> Result<bool, String> {
    let src = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let first = src.lines().next().unwrap_or("");
    let spec = first.split_once("expect:").ok_or("no `expect:` on first line")?.1;
    let mut ok = true;
    for case in spec.split_whitespace() {
        let (range, want) = case.split_once('=').ok_or("bad case")?;
        let (a, b) = parse_range(range).ok_or("bad range")?;
        let got = enclosing(path, a, b)?;
        // `got` is `<name> <s>-<e>`; compare the name only.
        let got_name = got.split(' ').next().unwrap_or("");
        let pass = got_name == want;
        ok &= pass;
        let file = path.file_name().unwrap().to_string_lossy();
        println!("{} {file} {range} want={want} got={got}", if pass { "PASS" } else { "FAIL" });
    }
    Ok(ok)
}

fn git(dir: &Path, args: &[&str], index: Option<&Path>) -> (bool, String) {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).stderr(Stdio::null());
    c.env("GIT_AUTHOR_NAME", "probe").env("GIT_AUTHOR_EMAIL", "probe@example.invalid");
    c.env("GIT_COMMITTER_NAME", "probe").env("GIT_COMMITTER_EMAIL", "probe@example.invalid");
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    let out = c.output().expect("git failed to start");
    (out.status.success(), String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

fn git_ok(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    match git(dir, args, index) {
        (true, o) => Ok(o),
        _ => Err(format!("git {args:?} failed in {}", dir.display())),
    }
}

fn index_path(wt: &Path) -> Result<PathBuf, String> {
    let d = git_ok(wt, &["rev-parse", "--path-format=absolute", "--git-dir"], None)?;
    Ok(PathBuf::from(d).join("index"))
}

fn sha(p: &Path) -> String {
    let o = Command::new("shasum").args(["-a", "256"]).arg(p).output().expect("shasum");
    String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string()
}

/// Snapshot of the worktree including uncommitted + untracked changes as a temp commit on top of HEAD.
fn snapshot(wt: &Path, tag: &str) -> Result<(String, String), String> {
    let idx = index_path(wt)?;
    let tmp = std::env::temp_dir().join(format!("conflict-idx-{}-{tag}", std::process::id()));
    fs::copy(&idx, &tmp).map_err(|e| format!("copy index: {e}"))?;
    let r = (|| {
        git_ok(wt, &["add", "-A"], Some(&tmp))?;
        let tree = git_ok(wt, &["write-tree"], Some(&tmp))?;
        let head = git_ok(wt, &["rev-parse", "HEAD"], None)?;
        let commit = git_ok(wt, &["commit-tree", &tree, "-p", &head, "-m", "agent-pet snapshot"], None)?;
        Ok((commit, head))
    })();
    let _ = fs::remove_file(&tmp);
    r
}

fn merge(a: &Path, b: &Path) -> Result<(), String> {
    let (ia, ib) = (index_path(a)?, index_path(b)?);
    let before = [
        (sha(&ia), git_ok(a, &["--no-optional-locks", "status", "--porcelain"], None)?),
        (sha(&ib), git_ok(b, &["--no-optional-locks", "status", "--porcelain"], None)?),
    ];
    let t0 = Instant::now();
    let (ca, ha) = snapshot(a, "a")?;
    let (cb, hb) = snapshot(b, "b")?;
    let t1 = Instant::now();
    let base = git_ok(a, &["merge-base", &ha, &hb], None)?;
    let (clean, out) = git(a, &["merge-tree", "--write-tree", "--name-only", "--merge-base", &base, &ca, &cb], None);
    let t2 = Instant::now();
    let mut lines = out.lines();
    let tree = lines.next().unwrap_or("");
    let files: Vec<&str> = lines.take_while(|l| !l.is_empty()).collect();
    println!("result-tree: {tree}");
    println!("clean: {clean}");
    println!("conflicts: {}", files.len());
    for f in &files {
        println!("  {f}");
    }
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    println!("ms: total={:.1} snapshot={:.1} merge-tree={:.1}", ms(t2 - t0), ms(t1 - t0), ms(t2 - t1));
    let after = [
        (sha(&ia), git_ok(a, &["--no-optional-locks", "status", "--porcelain"], None)?),
        (sha(&ib), git_ok(b, &["--no-optional-locks", "status", "--porcelain"], None)?),
    ];
    for (i, n) in ["A", "B"].iter().enumerate() {
        println!(
            "unchanged {n}: index-sha256={} status={}",
            before[i].0 == after[i].0,
            before[i].1 == after[i].1
        );
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r: Result<i32, String> = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["enclosing", file, range] => parse_range(range)
            .ok_or_else(|| "range must be a-b".to_string())
            .and_then(|(a, b)| enclosing(Path::new(file), a, b))
            .map(|s| {
                println!("{s}");
                0
            }),
        ["check", file] => check(Path::new(file)).map(|ok| if ok { 0 } else { 1 }),
        ["merge", a, b] => merge(Path::new(a), Path::new(b)).map(|_| 0),
        _ => Err("usage: conflict enclosing <file> <a-b> | check <fixture> | merge <wtA> <wtB>".into()),
    };
    match r {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    }
}
