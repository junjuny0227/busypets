<div align="center">

<img src="assets/icons/app-icon-1024.png" width="128" height="128" alt="">

# busypets

**每个 AI 编程代理会话一只像素宠物。两个代理碰到同一段代码时，宠物们会打起来。**

[网站](https://junjuny0227.github.io/busypets/zh-Hans/) · [下载](https://github.com/junjuny0227/busypets/releases/latest)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · 简体中文

</div>

busypets 是一个小巧的 macOS 菜单栏应用。每个 Claude Code、Codex CLI、Copilot CLI 或 Antigravity CLI 会话都会在屏幕底部出现一只史莱姆，展示代理正在做什么。同一仓库中的两个代理编辑同一个文件或同一个函数时，它们的宠物会互相瞪视、打架或被闪电击中，代理也会收到警告，从而自行避开。所有处理都在本机完成。

<!-- 演示 GIF(两个代理的宠物为同一个函数打架)在从真实应用中录制后放在这里。 -->

## 功能

- **每个代理会话一只宠物。** 宠物生活在主屏幕底部，显示在包括全屏应用在内的所有窗口之上。点击宠物身体以外的地方会直接穿透到下面的窗口。
- **宠物展示代理的状态:**

  | 状态 | 何时 | 史莱姆的动作 |
  |---|---|---|
  | Idle | 没有活动 | 软软地呼吸，偶尔蹦一下 |
  | Thinking | 提交提示后、工具之间、读取文件时 | 头顶出现思考气泡 |
  | Typing | 代理编辑文件时 | 在小笔记本电脑前打字 |
  | Building | 代理运行构建或测试命令时 | 抡锤子 |
  | Juggling | 有 1 个子代理在运行时 | 弹一只小史莱姆 |
  | Conducting | 有 2 个及以上子代理在运行时 | 指挥与子代理数量相同的小史莱姆 |
  | 等待批准 | 代理请求权限时 | 冒出 `!` 并向光标靠近 |
  | 完成 | 代理结束本轮时 | 闪光跳一下，并保留闪光直到你查看 |
  | 错误 | 工具调用失败时 | 被压扁，头顶冒星星(约 3 秒) |
  | 冲突 | 另一个代理编辑同一段代码时 | 见下文 |

- **冲突分三级**，只比较在同一仓库(同一文件夹或不同 worktree)中工作的代理:
  1. 同一文件: 宠物们互相瞪视。
  2. 同一函数: 打架。
  3. 确定会产生合并冲突: 被闪电击中。

  即将进行编辑的代理会在上下文中收到警告。busypets 从不阻止编辑。
- **点击宠物**会把该代理的终端标签页或编辑器窗口带到前台。名称标签显示文件夹和 git 分支，菜单栏的会话列表会显示状态和最后使用的工具。
- **菜单栏图标**中有会话列表、冲突、Go to waiting agent(⇧⌥⌘P)、Hide pets(⌥⌘P)、Do not disturb 和 Settings…。宠物种类(史莱姆、美西螈、小熊猫、企鹅、小龙)、宠物大小、文字大小、名牌、声音提醒(默认关闭)和代理连接都在设置窗口中。

## 支持的代理

| 代理 | 级别 | busypets 修改的配置文件 | 连接后需要做的事 |
|---|---|---|---|
| Claude Code | 完整 | `~/.claude/settings.json` | 无 |
| Codex CLI | 完整(没有错误状态: Codex 不报告工具失败) | `~/.codex/hooks.json` | Codex 会要求逐个信任钩子。在 "Hooks need review" 界面(或 `/hooks`)中，只信任 Source 为 `~/.codex/hooks.json` 且命令包含 busypets 的钩子。不要使用 "Trust all"。 |
| Copilot CLI | 完整 | `~/.copilot/hooks/busypets.json` | 无 |
| Antigravity CLI | 完整(警告在编辑之后立即送达) | `~/.gemini/config/hooks.json` 中的 `busypets` 条目 | 重新启动正在运行的 `agy` 会话。Antigravity 的 IDE 和应用也读取同一个文件，因此它们的代理会话也会显示为宠物(尚未测量 IDE 和应用的负载)。 |

级别: **完整**表示宠物状态、冲突检测和代理警告都可用。代理不发送事件的状态不会出现。busypets 在合并条目之前，会把每个配置文件备份到同一文件夹(`.busypets.bak`)。今后会逐步支持更多代理。

## 安装

1. 从[最新发布](https://github.com/junjuny0227/busypets/releases/latest)下载 `busypets-<版本>.dmg`。
2. 打开 `.dmg`，**在访达(Finder)中把 `busypets.app` 拖到“应用程序”(Applications)文件夹。** 不要直接在磁盘映像中打开应用，也不要用终端或脚本复制它: 那样 macOS 会在临时位置运行它(App Translocation)，busypets 会拒绝连接代理。
3. 从“应用程序”文件夹打开 busypets。如果出现无法打开的提示，关闭它，前往 **系统设置 › 隐私与安全性**(System Settings › Privacy & Security)，在安全性部分点击 **仍要打开**(Open Anyway)，再用密码或触控 ID 确认。在 macOS 15 及更高版本中，右键 › 打开已无法绕过这一步。也可以运行 `xattr -dr com.apple.quarantine "/Applications/busypets.app"`(项目未测试过此方法)。
4. busypets 启动后，首次运行提示会列出在这台 Mac 上找到的代理。勾选要连接的代理并点击 **Connect**。**在你打开并批准应用之前，busypets 不会添加任何代理钩子。** 批准之前，不要在终端中运行应用包内的任何程序: macOS 会把它停在批准提示上。
5. 如果看不到菜单栏图标，点击菜单栏右侧的 `≪` 显示隐藏的项目(带刘海的 Mac)。
6. **更新:** busypets 会在后台下载新版本，并在解压之前校验签名。准备好后，菜单中会出现 **Install version x.y.z and restart**，点击之前不会有任何改变。如果菜单显示的是 **New version x.y.z available**(应用无法替换自身，例如从没有写入权限的文件夹运行)，请退出 busypets，用同样的方法把新版本拖到“应用程序”文件夹，然后在再次使用代理之前先打开一次应用(如果被拦截，按第 3 步批准)。

busypets 没有代码签名，也没有公证: 作者没有 Apple Developer 账号。每个发布都会列出 `.dmg` 的 SHA-256，可以用 `shasum -a 256 -c busypets-<版本>.dmg.sha256` 校验。

## 隐私

- 唯一的网络请求是每小时一次(或在菜单中选择 Check for updates 时)在 GitHub Releases 上检查新版本，以及有新版本时下载它。可在 Settings… › General › Check for updates automatically 中关闭。
- 你的代码和对话永远不会离开你的 Mac。钩子事件只通过本地套接字从代理发送到应用。

## 卸载

1. 打开 Settings… › Agents，点击 **Disconnect all**。这会从所有代理配置中删除 busypets 钩子，并关闭登录时打开(Open at login)。
2. 退出 busypets，把它从“应用程序”文件夹移到废纸篓。

如果没有先断开连接就删除了应用，代理仍会正常工作而不会报错: busypets 不存在时，钩子会静默结束。不过上表中的配置文件里会留下条目。要删除它们，可以重新安装 busypets 并使用 Disconnect all，或者手动删除: `~/.claude/settings.json` 和 `~/.codex/hooks.json` 中命令包含 `busypets` 的钩子、`~/.copilot/hooks/busypets.json` 文件，以及 `~/.gemini/config/hooks.json` 中的 `busypets` 键。设置保存在 `~/Library/Application Support/busypets/`。

## 已知限制

- 无法检测通过 shell 命令进行的编辑(例如 Bash 中的 `sed`)，只检测代理的编辑工具。
- 不比较同一仓库的不同克隆，只比较一个克隆的文件夹和 worktree。
- 宠物只显示在主显示器上。
- 仅支持 macOS。Windows 和 Linux 在计划中。需要 macOS 14 或更高版本，已在 macOS 27(Apple silicon)上确认。Intel 版本尚未实际运行过。
- Antigravity CLI 没有等待批准和会话结束事件，冲突警告在编辑之后而不是之前送达代理。
- 第一次点击属于某个终端应用的宠物时，macOS 会询问是否允许 busypets 控制该应用。如果拒绝，点击只会把该应用带到前台。
- 对于 VS Code 和 Cursor，点击只能把窗口带到前台，无法选中终端面板。

## 构建、贡献与许可

从源码构建需要 Rust stable(见 `rust-toolchain.toml`)和 Xcode 命令行工具:

```sh
cargo test --workspace                       # 测试
sh scripts/build-app.sh 0.1.0                # 通用 dist/busypets.app(需要两个 Rust macOS 目标和 Node)
sh scripts/build-dmg.sh 0.1.0                # dist/busypets-0.1.0.dmg 及其 .sha256
```

自己构建的应用与下载的应用安装方式相同: 在访达中把 `dist/busypets.app` 拖到“应用程序”文件夹。

欢迎提交 issue 和拉取请求。提交拉取请求之前，请运行 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 和 `sh scripts/check-core-deps.sh`。设计文档和计划在 `docs/` 中(韩语)。

busypets 以 [MIT 许可证](LICENSE)发布。像素画使用 [pixelfx](https://github.com/patch-gg/pixelfx)(MIT)制作，并改编了 Sprite Fusion 的特效(MIT)；文字使用 [Galmuri](https://github.com/quiple/galmuri) 字体(SIL Open Font License 1.1)。完整声明见 [NOTICE](NOTICE)。
