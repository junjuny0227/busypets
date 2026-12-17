//! 명령줄 해석(손으로 쓴 작은 파서).

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `busypets hook --agent <id> [--event <이름>]`
    Hook {
        agent: String,
        event: Option<String>,
    },
    /// 인자 없음: 메뉴바 앱(macOS. 다른 OS에서는 `serve`와 같다)
    App,
    /// `busypets serve`
    Serve,
    /// `busypets status`
    Status,
    Help,
    Version,
    /// `busypets __finish-update <pid> <준비한 .app> <바꿀 .app>`: 앱이 자동 업데이트를 설치할 때 스스로 띄우는
    /// 도우미(계획 5 Task 4a). 사용법에는 보이지 않는다.
    FinishUpdate {
        pid: u32,
        staged: std::path::PathBuf,
        target: std::path::PathBuf,
    },
}

pub const USAGE: &str = "\
usage:
  busypets                                   run the menu bar app with the pets overlay
  busypets hook --agent <id> [--event <name>]  forward a hook event from stdin (id: claude, codex, antigravity, copilot)
  busypets serve                             run the engine without UI and print snapshots as JSON lines
  busypets status                            show whether the app runs, hook installs and sessions
  busypets --version | --help";

pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((first, rest)) = args.split_first() else {
        return Ok(Command::App);
    };
    match first.as_str() {
        "hook" => parse_hook(rest),
        "serve" => no_more(rest, Command::Serve),
        "status" => no_more(rest, Command::Status),
        "-h" | "--help" | "help" => Ok(Command::Help),
        "-V" | "--version" => Ok(Command::Version),
        "__finish-update" => match rest {
            [pid, staged, target] if !staged.is_empty() && !target.is_empty() => {
                Ok(Command::FinishUpdate {
                    pid: pid.parse().map_err(|_| format!("bad pid `{pid}`"))?,
                    staged: staged.into(),
                    target: target.into(),
                })
            }
            _ => Err("`__finish-update` needs <pid> <staged app> <target app>".into()),
        },
        other => Err(format!("unknown command `{other}`")),
    }
}

fn no_more(rest: &[String], cmd: Command) -> Result<Command, String> {
    match rest.first() {
        None => Ok(cmd),
        Some(arg) => Err(format!("unexpected argument `{arg}`")),
    }
}

fn parse_hook(rest: &[String]) -> Result<Command, String> {
    let mut agent = None;
    let mut event = None;
    let mut it = rest.iter();
    while let Some(arg) = it.next() {
        let slot = match arg.as_str() {
            "--agent" => &mut agent,
            "--event" => &mut event,
            other => return Err(format!("unexpected argument `{other}`")),
        };
        match it.next() {
            Some(value) if !value.is_empty() => *slot = Some(value.clone()),
            _ => return Err(format!("`{arg}` needs a value")),
        }
    }
    let agent = agent.ok_or("`hook` needs --agent <id>")?;
    Ok(Command::Hook { agent, event })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, String> {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn parses_commands() {
        assert_eq!(p(&[]), Ok(Command::App));
        assert_eq!(p(&["serve"]), Ok(Command::Serve));
        assert_eq!(p(&["status"]), Ok(Command::Status));
        assert_eq!(
            p(&["hook", "--agent", "copilot", "--event", "preToolUse"]),
            Ok(Command::Hook {
                agent: "copilot".into(),
                event: Some("preToolUse".into())
            })
        );
        assert_eq!(
            p(&["hook", "--agent", "claude"]),
            Ok(Command::Hook {
                agent: "claude".into(),
                event: None
            })
        );
        assert!(p(&["hook"]).is_err());
        assert!(p(&["hook", "--agent"]).is_err());
        assert!(p(&["hook", "--agent", "claude", "x"]).is_err());
        assert!(p(&["serve", "x"]).is_err());
        assert!(p(&["nope"]).is_err());
    }

    #[test]
    fn parses_hidden_finish_update() {
        assert_eq!(
            p(&[
                "__finish-update",
                "42",
                "/d/busypets.app",
                "/A/busypets.app"
            ]),
            Ok(Command::FinishUpdate {
                pid: 42,
                staged: "/d/busypets.app".into(),
                target: "/A/busypets.app".into(),
            })
        );
        assert!(p(&["__finish-update", "x", "/a", "/b"]).is_err());
        assert!(p(&["__finish-update", "1", "/a"]).is_err());
        assert!(p(&["__finish-update", "1", "", "/b"]).is_err());
        assert!(!USAGE.contains("__finish-update"));
    }
}
