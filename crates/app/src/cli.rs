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
}
