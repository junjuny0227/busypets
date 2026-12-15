//! 바뀐 줄을 감싸는 함수 찾기(tree-sitter). 계획 1 질문 9, 스펙 6.4.

use std::path::Path;

use tree_sitter::{Language, Node, Parser};

/// 줄 범위를 감싸는 함수의 키.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Enclosing {
    /// 가장 안쪽의 이름 있는 함수나 메서드(Rust `Type::method`, 그 밖 `Class.method`).
    Function(String),
    /// 지원하는 언어지만 함수 밖이다.
    None,
    /// 지원하지 않는 언어(1단계까지만 판단한다).
    Unsupported,
}

#[derive(Clone, Copy)]
enum Lang {
    Rust,
    Ts,
    Tsx,
    Js,
    Python,
    Go,
}

impl Lang {
    fn for_path(path: &Path) -> Option<Lang> {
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

    fn language(self) -> Language {
        match self {
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::Ts => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Js => tree_sitter_javascript::LANGUAGE.into(),
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::Go => tree_sitter_go::LANGUAGE.into(),
        }
    }
}

/// `lines`(1부터, 양끝 포함)를 감싸는 가장 안쪽의 이름 있는 함수. 언어는 확장자로 고른다.
/// 익명 클로저·콜백·람다·함수 리터럴은 건너뛰고 바깥의 이름 있는 함수를 보고한다.
pub fn enclosing_function(path: &Path, source: &str, lines: (u32, u32)) -> Enclosing {
    let Some(lang) = Lang::for_path(path) else {
        return Enclosing::Unsupported;
    };
    let mut parser = Parser::new();
    if parser.set_language(&lang.language()).is_err() {
        return Enclosing::Unsupported;
    }
    let Some(tree) = parser.parse(source, None) else {
        return Enclosing::None;
    };
    let (a, b) = (lines.0 as usize, lines.1 as usize);
    let mut best = None;
    find(
        tree.root_node(),
        lang,
        source.as_bytes(),
        (a, b),
        0,
        &mut best,
    );
    match best {
        Some((_, name)) => Enclosing::Function(name),
        None => Enclosing::None,
    }
}

/// [a, b]와 겹치는 노드 중 가장 깊은 이름 있는 함수를 `best`에 남긴다.
/// 익명 함수는 이름이 없어 고르지 않지만 그 안으로는 내려간다.
fn find(
    node: Node,
    lang: Lang,
    src: &[u8],
    (a, b): (usize, usize),
    depth: usize,
    best: &mut Option<(usize, String)>,
) {
    let (start, end) = (node.start_position().row + 1, node.end_position().row + 1);
    if end < a || start > b {
        return;
    }
    if let Some(name) = func_name(node, lang, src)
        && best.as_ref().is_none_or(|(d, _)| depth > *d)
    {
        *best = Some((depth, name));
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        find(child, lang, src, (a, b), depth + 1, best);
    }
}

fn text<'a>(node: Node, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn field(node: Node, name: &str, src: &[u8]) -> Option<String> {
    node.child_by_field_name(name)
        .map(|c| text(c, src).to_string())
}

/// 함수 모양 노드의 키. 익명(클로저, 람다, 콜백)이거나 함수가 아니면 None.
fn func_name(node: Node, lang: Lang, src: &[u8]) -> Option<String> {
    match (lang, node.kind()) {
        (Lang::Rust, "function_item") => {
            let name = field(node, "name", src)?;
            // `impl X { fn f }`, `trait X { fn f }` 바로 안의 함수는 `X::f`
            let owner = node
                .parent()
                .and_then(|p| p.parent())
                .filter(|o| matches!(o.kind(), "impl_item" | "trait_item"));
            Some(match owner {
                Some(o) => {
                    let ty = field(o, "type", src)
                        .or_else(|| field(o, "name", src))
                        .unwrap_or_default();
                    let ty = ty.split('<').next().unwrap_or("").trim();
                    format!("{ty}::{name}")
                }
                None => name,
            })
        }
        (Lang::Python, "function_definition") => {
            let name = field(node, "name", src)?;
            let mut parent = node.parent()?;
            if parent.kind() == "decorated_definition" {
                parent = parent.parent()?;
            }
            // class 본문(block) 바로 안의 def는 `Class.method`
            match parent.parent().filter(|c| c.kind() == "class_definition") {
                Some(class) => Some(format!("{}.{name}", field(class, "name", src)?)),
                None => Some(name),
            }
        }
        (Lang::Go, "function_declaration") => field(node, "name", src),
        (Lang::Go, "method_declaration") => {
            let name = field(node, "name", src)?;
            let receiver = node.child_by_field_name("receiver")?;
            // `(f *Foo)`, `(Foo)`, `(s *Stack[T])` → 타입 이름
            let ty = text(receiver, src).trim_matches(|c| c == '(' || c == ')');
            let ty = ty
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches('*');
            let ty = ty.split('[').next().unwrap_or(ty);
            Some(format!("{ty}.{name}"))
        }
        (
            Lang::Ts | Lang::Tsx | Lang::Js,
            "function_declaration" | "generator_function_declaration",
        ) => field(node, "name", src),
        (Lang::Ts | Lang::Tsx | Lang::Js, "method_definition") => {
            let name = field(node, "name", src)?;
            let class = node
                .parent()
                .and_then(|p| p.parent())
                .filter(|c| c.kind().contains("class"))
                .and_then(|c| field(c, "name", src));
            Some(match class {
                Some(class) => format!("{class}.{name}"),
                None => name,
            })
        }
        // `const f = () => {}`, `{ f: () => {} }`, `class A { f = () => {} }`는 붙은 이름을 쓴다.
        // 콜백 인자처럼 이름이 붙지 않은 함수는 None(바깥 함수가 이긴다).
        (
            Lang::Ts | Lang::Tsx | Lang::Js,
            "arrow_function" | "function_expression" | "function" | "generator_function",
        ) => {
            let parent = node.parent()?;
            match parent.kind() {
                "variable_declarator" => field(parent, "name", src),
                "pair" => field(parent, "key", src),
                "public_field_definition" | "field_definition" => {
                    field(parent, "name", src).or_else(|| field(parent, "property", src))
                }
                "assignment_expression" => field(parent, "left", src),
                _ => None,
            }
        }
        _ => None,
    }
}
