#!/bin/sh
# hook 실험 폴더(spikes/out/hook-lab)와 에이전트별 프로젝트 범위 hook 설정을 만든다.
# 에이전트의 사용자 전역 설정(~/.claude 등)은 건드리지 않는다.
# 여러 번 실행해도 된다: 실험 프로젝트는 없을 때만 만들고, 설정 파일은 매번 다시 쓴다.
set -eu

REPO="$(cd "$(dirname "$0")/.." && pwd)"
LAB="$REPO/spikes/out/hook-lab"
HOOKLOG="$REPO/spikes/probe/target/release/hooklog"

if [ ! -x "$HOOKLOG" ]; then
  echo "hooklog가 없다. 먼저 cargo build --release --manifest-path spikes/probe/Cargo.toml" >&2
  exit 1
fi

# 1. 작은 Rust 프로젝트: 함수 2개와 실패하는 테스트 1개
if [ ! -d "$LAB" ]; then
  mkdir -p "$REPO/spikes/out"
  cargo new --lib --vcs none --name hook_lab "$LAB" >/dev/null
  cat > "$LAB/src/lib.rs" <<'EOF'
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

pub fn mul(a: i32, b: i32) -> i32 {
    a * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_works() {
        assert_eq!(add(2, 2), 4);
    }

    // 일부러 실패하는 테스트 (PostToolUseFailure 관찰용)
    #[test]
    fn mul_is_wrong_on_purpose() {
        assert_eq!(mul(2, 3), 5);
    }
}
EOF
  printf '/target\n' > "$LAB/.gitignore"
  git -C "$LAB" init -q
  git -C "$LAB" add -A
  git -C "$LAB" -c user.name=hook-lab -c user.email=hook-lab@example.invalid commit -q -m "init hook lab"
fi

# 2. Claude Code: .claude/settings.local.json (프로젝트 범위, 로컬 전용)
#    스펙 3절의 12개 이벤트 + Interrupt(Esc 관찰용, v2.1.335+).
#    matcher를 지원하는 이벤트는 "*", 지원하지 않는 이벤트는 matcher를 생략한다.
mkdir -p "$LAB/.claude"
CMD="$HOOKLOG --agent claude"
entry() { # $1 = 이벤트, $2 = matcher 사용 여부(1/0)
  if [ "$2" = 1 ]; then
    printf '    "%s": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "%s" }] }]' "$1" "$CMD"
  else
    printf '    "%s": [{ "hooks": [{ "type": "command", "command": "%s" }] }]' "$1" "$CMD"
  fi
}
{
  echo '{'
  echo '  "hooks": {'
  entry SessionStart 1;       echo ','
  entry SessionEnd 1;         echo ','
  entry UserPromptSubmit 0;   echo ','
  entry PreToolUse 1;         echo ','
  entry PostToolUse 1;        echo ','
  entry PostToolUseFailure 1; echo ','
  entry Notification 1;       echo ','
  entry PermissionRequest 1;  echo ','
  entry SubagentStart 1;      echo ','
  entry SubagentStop 1;       echo ','
  entry Stop 0;               echo ','
  entry PreCompact 1;         echo ','
  entry Interrupt 0;          echo
  echo '  }'
  echo '}'
} > "$LAB/.claude/settings.local.json"

echo "hook-lab: $LAB"
