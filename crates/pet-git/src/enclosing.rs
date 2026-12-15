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

/// 이름 있는 함수 하나의 줄 범위. 줄은 1부터, 양끝 포함.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSpan {
    /// `enclosing_function`과 같은 키(Rust `Type::method`, 그 밖 `Class.method`).
    pub name: String,
    pub start: u32,
    pub end: u32,
    /// 구문 트리 깊이. 겹치는 span 중 깊은 것이 안쪽이다.
    pub depth: u32,
}

/// 파일을 한 번 파싱해 이름 있는 함수의 span을 모두 돌려준다(문서 순서, 바깥이 안쪽보다 먼저).
/// 지원하지 않는 확장자면 None. 줄마다 함수를 고를 때는 `innermost_function`을 쓴다.
pub fn function_spans(path: &Path, source: &str) -> Option<Vec<FunctionSpan>> {
    let lang = Lang::for_path(path)?;
    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;
    let Some(tree) = parser.parse(source, None) else {
        return Some(Vec::new());
    };
    let src = source.as_bytes();
    let mut spans = Vec::new();
    // 깊이 중첩된 파일에서도 스택이 넘치지 않게 커서로 반복해 걷는다
    let mut cursor = tree.walk();
    let mut depth = 0u32;
    loop {
        let node = cursor.node();
        if let Some(name) = func_name(node, lang, src) {
            spans.push(FunctionSpan {
                name,
                start: node.start_position().row as u32 + 1,
                end: node.end_position().row as u32 + 1,
                depth,
            });
        }
        if cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Some(spans);
            }
            depth -= 1;
        }
    }
}

/// `lines`(1부터, 양끝 포함)와 겹치는 span 중 가장 깊은 것의 이름. 깊이가 같으면 앞의 것.
/// `spans`는 `function_spans`가 돌려준 순서 그대로여야 한다.
pub fn innermost_function(spans: &[FunctionSpan], (a, b): (u32, u32)) -> Option<&str> {
    let mut best: Option<&FunctionSpan> = None;
    for span in spans {
        if span.end < a || span.start > b {
            continue;
        }
        if best.is_none_or(|s| span.depth > s.depth) {
            best = Some(span);
        }
    }
    best.map(|s| s.name.as_str())
}

/// `lines`(1부터, 양끝 포함)를 감싸는 가장 안쪽의 이름 있는 함수. 언어는 확장자로 고른다.
/// 익명 클로저·콜백·람다·함수 리터럴은 건너뛰고 바깥의 이름 있는 함수를 보고한다.
pub fn enclosing_function(path: &Path, source: &str, lines: (u32, u32)) -> Enclosing {
    let Some(spans) = function_spans(path, source) else {
        return Enclosing::Unsupported;
    };
    match innermost_function(&spans, lines) {
        Some(name) => Enclosing::Function(name.to_string()),
        None => Enclosing::None,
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
