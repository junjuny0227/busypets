use std::path::{Path, PathBuf};

use pet_git::{Enclosing, enclosing_function};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/enclosing")
}

fn name(path: &str, source: &str, lines: (u32, u32)) -> Enclosing {
    enclosing_function(Path::new(path), source, lines)
}

fn func(s: &str) -> Enclosing {
    Enclosing::Function(s.to_string())
}

/// fixture 첫 줄의 `expect: <a>-<b>=<이름|none> …`을 모두 확인한다.
#[test]
fn fixtures_match_expectations() {
    let mut cases = 0;
    let mut failures = Vec::new();
    for file in [
        "sample.rs",
        "sample.ts",
        "sample.js",
        "sample.py",
        "sample.go",
    ] {
        let path = fixture_dir().join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let first = source.lines().next().unwrap();
        let spec = first
            .split_once("expect:")
            .expect("expect: on first line")
            .1;
        for case in spec.split_whitespace() {
            let (range, want) = case.split_once('=').unwrap();
            let (a, b) = range.split_once('-').unwrap();
            let lines = (a.parse().unwrap(), b.parse().unwrap());
            let want = if want == "none" {
                Enclosing::None
            } else {
                func(want)
            };
            let got = enclosing_function(&path, &source, lines);
            cases += 1;
            if got != want {
                failures.push(format!("{file} {range}: want {want:?}, got {got:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(cases, 32);
}

#[test]
fn closure_reports_enclosing_named_function() {
    let rust = "fn outer(xs: &[i32]) -> i32 {\n    let f = |x: i32| {\n        x * 2\n    };\n    f(xs[0])\n}\n";
    assert_eq!(name("a.rs", rust, (3, 3)), func("outer"));

    let rust_method = "struct Foo;\nimpl Foo {\n    fn bar(&self, xs: &[i32]) -> i32 {\n        xs.iter()\n            .map(|x| {\n                x + 1\n            })\n            .sum()\n    }\n}\n";
    assert_eq!(name("a.rs", rust_method, (6, 6)), func("Foo::bar"));

    let js = "function outer(xs) {\n  return xs.map((x) => {\n    return x * 2;\n  });\n}\n";
    assert_eq!(name("a.js", js, (3, 3)), func("outer"));
    let js_fn = "function outer(xs) {\n  xs.forEach(function (x) {\n    log(x);\n  });\n}\n";
    assert_eq!(name("a.mjs", js_fn, (3, 3)), func("outer"));

    let ts = "class Foo {\n  bar(xs: number[]): number[] {\n    return xs.map((x) => {\n      return x + 1;\n    });\n  }\n}\n";
    assert_eq!(name("a.ts", ts, (4, 4)), func("Foo.bar"));

    let py = "def outer(xs):\n    f = lambda x: (\n        x * 2\n    )\n    return [f(x) for x in xs]\n";
    assert_eq!(name("a.py", py, (3, 3)), func("outer"));

    let go = "package main\n\nfunc outer(xs []int) int {\n\tf := func(x int) int {\n\t\treturn x * 2\n\t}\n\treturn f(xs[0])\n}\n";
    assert_eq!(name("a.go", go, (5, 5)), func("outer"));
}

#[test]
fn arrow_function_uses_variable_name() {
    let js = "const arrow = (n) => {\n  return n * 2;\n};\n";
    assert_eq!(name("a.js", js, (2, 2)), func("arrow"));
    let tsx = "const arrow = (n: number) => {\n  return n * 2;\n};\n";
    assert_eq!(name("a.tsx", tsx, (2, 2)), func("arrow"));

    // 객체 키
    let obj = "const api = {\n  load: () => {\n    return 1;\n  },\n};\n";
    assert_eq!(name("a.js", obj, (3, 3)), func("load"));

    // 클래스 필드(TS, JS)
    let ts_field = "class Foo {\n  handle = (e: number) => {\n    return e;\n  };\n}\n";
    assert_eq!(name("a.ts", ts_field, (3, 3)), func("handle"));
    let js_field = "class Foo {\n  handle = (e) => {\n    return e;\n  };\n}\n";
    assert_eq!(name("a.jsx", js_field, (3, 3)), func("handle"));

    // 다른 함수 안의 이름 있는 화살표 함수는 안쪽 이름이 이긴다
    let nested =
        "function outer() {\n  const inner = () => {\n    return 1;\n  };\n  return inner();\n}\n";
    assert_eq!(name("a.js", nested, (3, 3)), func("inner"));
    assert_eq!(name("a.js", nested, (5, 5)), func("outer"));

    // Python 함수 안의 def도 가장 안쪽이 이긴다
    let py = "def outer():\n    def inner():\n        return 1\n    return inner()\n";
    assert_eq!(name("a.py", py, (3, 3)), func("inner"));
}

#[test]
fn unknown_extension_unsupported() {
    assert_eq!(
        name("Main.kt", "fun main() {}\n", (1, 1)),
        Enclosing::Unsupported
    );
    assert_eq!(name("README.md", "# hi\n", (1, 1)), Enclosing::Unsupported);
    assert_eq!(name("Makefile", "all:\n", (1, 1)), Enclosing::Unsupported);
}
