<div align="center">

<img src="assets/icons/app-icon-1024.png" width="128" height="128" alt="">

# busypets

**AI コーディングエージェントのセッションごとにピクセルペットを 1 匹。2 つのエージェントが同じコードに触れるとペット同士がけんかします。**

[Web サイト](https://junjuny0227.github.io/busypets/ja/) · [ダウンロード](https://github.com/junjuny0227/busypets/releases/latest)

[English](README.md) · [한국어](README.ko.md) · 日本語 · [简体中文](README.zh-Hans.md)

</div>

busypets は小さな macOS メニューバーアプリです。Claude Code、Codex CLI、Copilot CLI、Antigravity CLI のセッションごとにスライムが 1 匹画面の下に現れ、エージェントが何をしているかを見せます。同じリポジトリの 2 つのエージェントが同じファイルや同じ関数を編集すると、ペット同士がにらみ合い、けんかし、雷に打たれます。エージェントには警告が届くので、自分で衝突を避けられます。処理はすべてローカルで行います。

<!-- デモ GIF(同じ関数をめぐって 2 つのエージェントのペットがけんかする場面)は実際のアプリから撮影してここに置く。 -->

## できること

- **エージェントのセッション 1 つにペット 1 匹。** ペットはメイン画面の下側で暮らし、フルスクリーンアプリを含むすべてのウインドウの上に表示されます。ペットの体以外の場所のクリックは下のウインドウにそのまま届きます。
- **ペットがエージェントの状態を表します:**

  | 状態 | いつ | スライムの動き |
  |---|---|---|
  | Idle | 何も起きていない | ふわふわ呼吸し、ときどき跳ねる |
  | Thinking | プロンプト直後、ツールの合間、ファイルを読むとき | 頭の上に考えごとの吹き出し |
  | Typing | エージェントがファイルを編集するとき | 小さなノートパソコンでタイピング |
  | Building | エージェントがビルドやテストのコマンドを実行するとき | ハンマーを打つ |
  | Juggling | サブエージェントが 1 つ動いているとき | 小さなスライムを弾ませる |
  | Conducting | サブエージェントが 2 つ以上動いているとき | サブエージェントの数だけの小さなスライムを指揮する |
  | 承認待ち | エージェントが許可を求めているとき | `!` を出してカーソルの方へ近づく |
  | 完了 | エージェントがターンを終えたとき | きらりと跳ね、確認するまできらめきを残す |
  | エラー | ツール呼び出しが失敗したとき | つぶれて頭の上に星(約 3 秒) |
  | 衝突 | 別のエージェントが同じコードを編集するとき | 下記参照 |

- **衝突は 3 段階**で、同じリポジトリ(同じフォルダーでも別の worktree でも)で作業するエージェント同士だけを比べます。
  1. 同じファイル: ペット同士がにらみ合います。
  2. 同じ関数: けんかします。
  3. マージ衝突が確実: 雷が落ちます。

  編集しようとしているエージェントにはコンテキストとして警告が入ります。busypets が編集を止めることはありません。
- **ペットをクリックすると**、そのエージェントのターミナルタブやエディターウインドウが前面に来ます。名前タグにはフォルダーと git ブランチが表示され、メニューバーのセッション一覧で状態と最後のツールを確認できます。
- **メニューバーアイコン**にはセッション一覧、衝突、Go to waiting agent(⇧⌥⌘P)、Hide pets(⌥⌘P)、Do not disturb、Settings… があります。ペットの種類(スライム、ウーパールーパー、レッサーパンダ、ペンギン、ドラゴン)、ペットの大きさ、文字の大きさ、名札、サウンド通知(初期設定はオフ)、エージェントの接続は設定ウインドウにあります。

## 対応エージェント

| エージェント | レベル | busypets が変更する設定ファイル | 接続後にすること |
|---|---|---|---|
| Claude Code | フル | `~/.claude/settings.json` | なし |
| Codex CLI | フル(エラー状態なし: Codex はツールの失敗を知らせない) | `~/.codex/hooks.json` | Codex はフックごとに信頼を求めます。"Hooks need review" の画面(または `/hooks`)で、Source が `~/.codex/hooks.json` でコマンドに busypets を含むフックだけを信頼してください。"Trust all" は避けてください。 |
| Copilot CLI | フル | `~/.copilot/hooks/busypets.json` | なし |
| Antigravity CLI | フル(警告は編集の直後) | `~/.gemini/config/hooks.json` の `busypets` 項目 | 実行中の `agy` セッションを再起動してください。Antigravity の IDE とアプリも同じファイルを読むため、それらのエージェントセッションもペットとして現れます(IDE・アプリのペイロードは計測していません)。 |

レベル: **フル**はペットの状態、衝突検知、エージェントへの警告がすべて使えることを意味します。エージェントがイベントを送らない状態は表示されません。busypets は項目をマージする前に各設定ファイルを同じフォルダーにバックアップします(`.busypets.bak`)。対応エージェントは今後増やしていきます。

## インストール

1. [最新リリース](https://github.com/junjuny0227/busypets/releases/latest)から `busypets-<バージョン>.dmg` をダウンロードします。
2. `.dmg` を開き、**`busypets.app` を Finder で「アプリケーション」(Applications)フォルダーにドラッグします。** ディスクイメージの中から直接開いたり、ターミナルやスクリプトでコピーしたりしないでください。macOS が一時的な場所で実行し(App Translocation)、busypets がエージェントの接続を拒否します。
3. 「アプリケーション」フォルダーから busypets を開きます。開けないというメッセージが出たら閉じて、**システム設定 › プライバシーとセキュリティ**(System Settings › Privacy & Security)のセキュリティ欄で **このまま開く**(Open Anyway)をクリックし、パスワードか Touch ID で承認します。macOS 15 以降では右クリック › 開く ではこの制限を通過できません。代わりに `xattr -dr com.apple.quarantine "/Applications/busypets.app"` を実行する方法もあります(プロジェクトでは未検証)。
4. busypets が起動すると、初回起動の通知にこの Mac で見つかったエージェントが並びます。接続するものにチェックを入れて **Connect** をクリックします。**アプリを開いて承認するまで、エージェントへの接続(フック)は作られません。** 承認前にターミナルからアプリ内の実行ファイルを呼ばないでください。macOS の承認画面で止まります。
5. メニューバーアイコンが見えないときは、メニューバー右側の `≪` をクリックして隠れた項目を表示します(ノッチのある Mac)。
6. **アップデート:** busypets は新しいバージョンをバックグラウンドでダウンロードし、展開する前に署名を確認します。準備ができるとメニューに **Install version x.y.z and restart** が表示され、クリックするまで何も変わりません。代わりに **New version x.y.z available** が表示されたとき(書き込めないフォルダーから実行しているなど、アプリが自分を置き換えられないとき)は、busypets を終了し、新しいバージョンを同じ方法で「アプリケーション」フォルダーにドラッグし、エージェントを再び使う前にアプリを一度開きます(ブロックされたら手順 3 のように承認します)。

busypets はコード署名も公証もしていません。作者は Apple Developer アカウントを持っていません。各リリースに `.dmg` の SHA-256 を載せているので、`shasum -a 256 -c busypets-<バージョン>.dmg.sha256` で確認してください。

## プライバシー

- ネットワーク通信は 1 時間に 1 回(またはメニューの Check for updates を選んだとき)、GitHub Releases で新しいバージョンを確認することと、新しいバージョンがあるときにそれをダウンロードすることだけです。Settings… › General › Check for updates automatically でオフにできます。
- コードと会話が Mac の外に出ることはありません。フックのイベントはローカルソケットでエージェントからアプリへ送られるだけです。

## アンインストール

1. Settings… › Agents で **Disconnect all** をクリックします。すべてのエージェント設定から busypets のフックを削除し、ログイン時の起動(Open at login)をオフにします。
2. busypets を終了し、「アプリケーション」フォルダーからゴミ箱に移します。

接続を解除せずにアプリを削除しても、エージェントはエラーなく動きます。busypets がなければフックは何も出さずに終わるからです。ただし上の表の設定ファイルに項目が残ります。消すには busypets を再インストールして Disconnect all を使うか、手で削除します: `~/.claude/settings.json` と `~/.codex/hooks.json` のうちコマンドに `busypets` を含むフック、`~/.copilot/hooks/busypets.json` ファイル、`~/.gemini/config/hooks.json` の `busypets` キー。設定は `~/Library/Application Support/busypets/` にあります。

## 既知の制限

- シェルコマンドによる編集(例: Bash の `sed`)は検知できません。エージェントの編集ツールによるものだけを見ます。
- 同じリポジトリの別クローン同士は比べません。1 つのクローンのフォルダーと worktree だけを見ます。
- ペットはメインディスプレイにだけ表示されます。
- macOS のみ対応です。Windows と Linux は計画中です。macOS 14 以降が必要で、macOS 27(Apple silicon)で確認しました。Intel 版はまだ実行していません。
- Antigravity CLI には承認待ちとセッション終了のイベントがなく、衝突の警告は編集の前ではなく直後にエージェントに届きます。
- あるターミナルアプリのペットを初めてクリックすると、macOS が busypets にそのアプリの操作を許可するか尋ねます。拒否すると、クリックはそのアプリを前面に出すだけになります。
- VS Code と Cursor ではウインドウまでしか前面に出せず、ターミナルパネルは選べません。

## ビルド、コントリビュート、ライセンス

ソースからビルドするには Rust stable(`rust-toolchain.toml` を参照)と Xcode コマンドラインツールが必要です。

```sh
cargo test --workspace                       # テスト
sh scripts/build-app.sh 0.1.0                # ユニバーサルな dist/busypets.app(Rust の macOS ターゲット 2 つと Node が必要)
sh scripts/build-dmg.sh 0.1.0                # dist/busypets-0.1.0.dmg と .sha256
```

ビルドしたアプリもダウンロード版と同じ方法でインストールします: `dist/busypets.app` を Finder で「アプリケーション」フォルダーにドラッグします。

Issue とプルリクエストを歓迎します。プルリクエストの前に `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`sh scripts/check-core-deps.sh` を実行してください。設計ドキュメントと計画は `docs/` にあります(韓国語)。

busypets は [MIT ライセンス](LICENSE)で配布しています。ピクセルアートは [pixelfx](https://github.com/patch-gg/pixelfx)(MIT)で作り、Sprite Fusion のエフェクト(MIT)を翻案しています。文字には [Galmuri](https://github.com/quiple/galmuri) フォント(SIL Open Font License 1.1)を使っています。すべての表記は [NOTICE](NOTICE) にあります。
