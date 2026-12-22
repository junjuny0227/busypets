<div align="center">

<img src="assets/icons/app-icon-1024.png" width="128" height="128" alt="">

# busypets

**A pixel pet for every AI coding agent session, and a fight when two of them touch the same code.**

[Website](https://junjuny0227.github.io/busypets/) · [Download](https://github.com/junjuny0227/busypets/releases/latest)

English · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-Hans.md)

</div>

busypets is a small macOS menu bar app. Every Claude Code, Codex CLI, Copilot CLI or Antigravity CLI session gets its own slime at the bottom of your screen that shows what the agent is doing. When two agents in the same repository edit the same file or the same function, their pets glare, fight or get struck by lightning, and the agents receive a warning so they can steer clear. Everything runs locally.

<!-- Demo GIF (two agents' pets fighting over the same function) goes here once it is captured from the real app. -->

## What it does

- **One pet per agent session.** Pets live along the bottom of the main screen, above every window including full-screen apps. Clicks pass through everywhere except the pet itself.
- **The pet shows the agent's state:**

  | State | When | What the slime does |
  |---|---|---|
  | Idle | Nothing happening | Breathes softly, hops now and then |
  | Thinking | After a prompt, between tools, while reading files | Thought bubble over its head |
  | Typing | The agent edits a file | Types on a tiny laptop |
  | Building | The agent runs a build or test command | Hammers |
  | Juggling | One subagent running | Bounces a small slime |
  | Conducting | Two or more subagents running | Conducts a choir of small slimes, one per subagent |
  | Waiting for approval | The agent asks for permission | Shows `!` and moves toward your cursor |
  | Done | The agent finished its turn | Jumps with a sparkle and keeps sparkling until you check on it |
  | Error | A tool call failed | Squashes with stars over its head (about 3 seconds) |
  | Conflict | Another agent edits the same code | See below |

- **Conflicts in three levels**, only between agents working in the same repository (same folder or different worktrees):
  1. Same file: the pets glare at each other.
  2. Same function: they fight.
  3. A merge conflict is certain: lightning strikes.

  The agent about to make the edit also gets a warning in its context. busypets never blocks an edit.
- **Click a pet** to bring that agent's terminal tab or editor window to the front. Its name tag shows the folder and git branch, and the menu bar lists each session's state and last tool.
- **Menu bar icon** with the session list, conflicts, Go to waiting agent (⇧⌥⌘P), Hide pets (⌥⌘P), Do not disturb and Settings…. Pet type (slime, axolotl, red panda, penguin or dragon), pet size, text size, name tags, sounds (off by default) and agent connections live in the Settings window.

## Supported agents

| Agent | Level | Config file busypets changes | After connecting |
|---|---|---|---|
| Claude Code | Full | `~/.claude/settings.json` | Nothing |
| Codex CLI | Full (no Error state: Codex reports no tool failures) | `~/.codex/hooks.json` | Codex asks you to trust each hook. In the "Hooks need review" prompt (or `/hooks`), trust only the hooks whose Source is `~/.codex/hooks.json` and whose command contains busypets. Avoid "Trust all". |
| Copilot CLI | Full | `~/.copilot/hooks/busypets.json` | Nothing |
| Antigravity CLI | Full (warnings arrive right after the edit) | The `busypets` entry in `~/.gemini/config/hooks.json` | Restart running `agy` sessions. The Antigravity IDE and app read the same file, so their agent sessions show up as pets too (their payloads have not been measured). |

Levels: **Full** means pet states, conflict detection and agent warnings. Agents only show the states they report events for. busypets backs up each config file next to it (`.busypets.bak`) before merging its entries. More agents will be added over time.

## Install

1. Download `busypets-<version>.dmg` from the [latest release](https://github.com/junjuny0227/busypets/releases/latest).
2. Open the `.dmg` and **drag `busypets.app` into the `Applications` folder in Finder**. Do not open the app from inside the disk image, and do not copy it with Terminal or a script: macOS then runs it from a temporary location (App Translocation) and busypets refuses to connect your agents.
3. Open busypets from `Applications`. If macOS says it can't open the app, close that message, go to **System Settings › Privacy & Security**, click **Open Anyway** in the Security section and confirm with your password or Touch ID. On macOS 15 and later, right-click › Open no longer gets past this. Alternatively, run `xattr -dr com.apple.quarantine "/Applications/busypets.app"` (not tested by the project).
4. When busypets starts, its first-run alert lists the agents found on your Mac. Check the ones to connect and click **Connect**. **busypets adds no agent hooks until you have opened and approved the app.** Before that, do not run anything inside the app bundle from Terminal: macOS would hold it at the approval prompt.
5. If you can't see the menu bar icon, click `≪` on the right side of the menu bar to show hidden items (Macs with a notch).
6. **Updating:** busypets downloads new versions in the background and checks their signature before unpacking them. When one is ready, the menu shows **Install version x.y.z and restart**; nothing changes until you click it. If the menu shows **New version x.y.z available** instead (the app can't replace itself, e.g. it runs from a folder you can't write to), quit busypets, drag the new version into `Applications` the same way, then open the app once before you use your agents again (if macOS blocks it, approve it as in step 3).

busypets is not code-signed or notarized: the author has no Apple Developer account. Each release lists the SHA-256 of the `.dmg`; check it with `shasum -a 256 -c busypets-<version>.dmg.sha256`.

## Privacy

- The only network requests are the update check against GitHub Releases, once an hour or when you choose Check for updates in the menu, and downloading a new version when there is one. Turn the automatic check off in Settings… › General › Check for updates automatically.
- Your code and your conversations never leave your Mac. Hook events go from the agent to the app over a local socket.

## Uninstall

1. Open Settings… › Agents and click **Disconnect all**. This removes the busypets hooks from every agent config and turns off Open at login.
2. Quit busypets and move it from `Applications` to the Trash.

If you delete the app without disconnecting first, your agents keep working without errors: the hooks exit silently when busypets is missing. The leftover entries stay in the config files listed above, though. To remove them, reinstall busypets and use Disconnect all, or delete them by hand: the hooks whose command contains `busypets` in `~/.claude/settings.json` and `~/.codex/hooks.json`, the file `~/.copilot/hooks/busypets.json`, and the `busypets` key in `~/.gemini/config/hooks.json`. Settings are in `~/Library/Application Support/busypets/`.

## Known limitations

- Edits made through shell commands (for example `sed` in Bash) are not detected; only the agents' edit tools are.
- Separate clones of the same repository are not compared, only folders and worktrees of one clone.
- Pets appear on the main display only.
- macOS only. Windows and Linux are planned. Requires macOS 14 or later; tested on macOS 27 (Apple silicon). The Intel build has not been run yet.
- Antigravity CLI has no approval-waiting or session-end events, and its conflict warning reaches the agent right after the edit instead of before it.
- The first time you click a pet that belongs to a given terminal app, macOS asks whether busypets may control that app. If you decline, the click only brings the app to the front.
- For VS Code and Cursor, a click brings the window forward but cannot pick the terminal panel.

## Building, contributing and license

Build from source with Rust stable (see `rust-toolchain.toml`) and the Xcode command line tools:

```sh
cargo test --workspace                       # tests
sh scripts/build-app.sh 0.1.0                # universal dist/busypets.app (needs both Rust macOS targets and Node)
sh scripts/build-dmg.sh 0.1.0                # dist/busypets-0.1.0.dmg and its .sha256
```

Install the built app the same way as a download: drag `dist/busypets.app` into `Applications` in Finder.

Issues and pull requests are welcome. Before opening a pull request, run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `sh scripts/check-core-deps.sh`. Design notes and plans are in `docs/` (in Korean).

busypets is released under the [MIT License](LICENSE). The pixel art is made with [pixelfx](https://github.com/patch-gg/pixelfx) (MIT) and adapts Sprite Fusion effects (MIT); the text uses the [Galmuri](https://github.com/quiple/galmuri) font (SIL Open Font License 1.1). See [NOTICE](NOTICE) for the full notices.
