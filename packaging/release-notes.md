> **Unsigned beta.** Not code-signed or notarized; see "First open" below.

busypets puts a pixel pet on your screen for every AI coding agent session (Claude Code, Codex CLI, Copilot CLI, Antigravity CLI) and warns when two agents edit the same code. See the [README](https://github.com/{{REPO}}#readme) for details.

## Download

| File | Mac | SHA-256 |
|---|---|---|
| [`busypets-{{VERSION}}.dmg`](https://github.com/{{REPO}}/releases/download/v{{VERSION}}/busypets-{{VERSION}}.dmg) | macOS 14 or later, Apple silicon and Intel (one universal app). Tested on macOS 27. | `{{SHA256}}` |

## First open

1. Open the `.dmg` and, **in Finder, drag `busypets.app` into the `Applications` folder**. Do not open the app from inside the disk image.
2. Open busypets from `Applications`.
3. If macOS says it can't open the app, close that message. Go to **System Settings › Privacy & Security**, click **Open Anyway** for busypets, and confirm with your password or Touch ID.
4. When busypets starts, its first-run alert lists the agents found on your Mac. Check the ones to connect and click **Connect**.

busypets connects to your agents (adds its hooks) only after you have opened and approved the app. Until then, do not run anything inside the app bundle from Terminal: macOS would hold it at the approval prompt.

If you can't see the menu bar icon, click `≪` on the right side of the menu bar to show hidden items (Macs with a notch).

## Updating

From this version on, busypets updates itself. Once an hour, or when you choose **Check for updates** in the menu, it reads `latest.json` from the latest GitHub release, downloads the new app in the background, and checks its signature with the public key built into the app before unpacking it. When the update is ready, the menu shows **Install version x.y.z and restart**. Nothing is replaced until you click it. Turn the automatic check off in Settings… › General › Check for updates automatically.

If busypets can't replace itself (it runs from the disk image or from a folder you can't write to), the menu shows **New version x.y.z available** instead, and you update by hand:

1. Quit busypets (menu bar icon › Quit).
2. Drag the new version into `Applications` in Finder the same way, replacing the old one.
3. Open busypets once before you use your agents again. If macOS blocks it, approve it again as in step 3 above.

`busypets-{{VERSION}}-macos-universal.app.tar.gz`, its `.sig` and `latest.json` are for the in-app update. You don't need to download them.

## Alternative: remove the quarantine flag

Instead of step 3 you can run, after dragging the app into `Applications`:

```sh
xattr -dr com.apple.quarantine "/Applications/busypets.app"
```

This path has not been tested by the project. Even then, open the app once before you use your agents.

## Verify the download

In the folder with both downloaded files:

```sh
shasum -a 256 -c busypets-{{VERSION}}.dmg.sha256
```

It prints `busypets-{{VERSION}}.dmg: OK` when the file is intact.
