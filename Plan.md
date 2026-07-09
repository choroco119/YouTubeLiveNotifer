# 計画書 (Plan.md)

## 目的
GitHubを利用してソースコードのバージョン管理を開始し、ユーザーへの実行ファイルの配布方法（GitHub Releases等）を整備する。また、Git操作における個人情報の漏洩を防ぐ設定を徹底する。

## 手順
1. **Gitの初期化とプライバシー設定**
   - リポジトリ内での `git init` 実行。
   - 個人情報漏洩防止のため、リポジトリローカルのGit設定（`user.name: choroco119`, `user.email: choroco119@users.noreply.github.com`）を確実に適用。
2. **`.gitignore` の作成**
   - `settings.json`、`last_state.json` 等のAPIキーが含まれるファイルや、ビルド成果物 `target/`、配布用バイナリ `dist/youtube_x_notifier.exe` をGit管理から確実に除外する。
3. **初期コミット**
   - ソースコード、ドキュメント、アセットファイルをGitにコミット。
4. **自動リリースワークフローの構築（オプション）**
   - GitHub Actionsを用いて、リポジトリにリリース用のタグ（例: `v1.0.0`）がプッシュされた際に、自動でリリースビルドを実行し、実行ファイルをビルド成果物としてリリース（Releases）に配布するワークフローファイル（`.github/workflows/release.yml`）を作成する。
