//! pet-agents: 에이전트별 hook payload 해석, 헤드리스 판별, 경고 출력, hook 설치.

pub mod claude;
pub mod codex;
pub mod config_merge;
pub mod connector;
pub mod copilot;
pub mod gemini;
mod payload;

use std::path::Path;

use pet_core::event::AgentId;

pub use connector::{AgentError, Capability, Connector};

/// 우리 hook 항목을 찾는 표식(명령 끝의 셸 주석).
pub const HOOK_MARKER: &str = "# busypets-hook";

/// 등록하는 hook 명령(스펙 8-7):
/// `"<exe>" hook --agent <id>[ --event <이름>] 2>/dev/null || true # busypets-hook`.
/// 앱을 지우거나 옮겨도 에이전트 쪽에서 오류가 나지 않게 셸에서 실패를 삼킨다.
/// 경로는 늘 큰따옴표로 감싸고, 큰따옴표 안에서 뜻이 있는 `\` `"` `$` `` ` ``는 백슬래시로 막는다.
pub fn hook_cmd(exe: &Path, agent: AgentId, event: Option<&str>) -> String {
    let mut quoted = String::new();
    for c in exe.to_string_lossy().chars() {
        if matches!(c, '\\' | '"' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    let event = event.map(|e| format!(" --event {e}")).unwrap_or_default();
    format!("\"{quoted}\" hook --agent {agent}{event} 2>/dev/null || true {HOOK_MARKER}")
}

/// v1 연결부. 순서는 claude, codex, gemini, copilot으로 고정한다(나머지는 Task 10–12에서 더한다).
pub fn all_connectors() -> Vec<Box<dyn Connector>> {
    vec![
        Box::new(claude::ClaudeConnector),
        Box::new(codex::CodexConnector),
        Box::new(gemini::GeminiConnector),
        Box::new(copilot::CopilotConnector),
    ]
}
