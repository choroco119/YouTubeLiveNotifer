# YouTube Live Notifier for X 仕様書

## 1. 概要
YouTubeの特定のチャンネルのライブ配信を自動で検知し、X（旧Twitter）に配信開始・定期リマインド・配信終了のポストを自動で投稿するGUIアプリケーション。
アプリを閉じても状態が保存され、再起動時に自動で監視を継続できる。

## 2. 動作環境・技術スタック
- **OS**: Windows 10 / 11
- **開発言語**: Rust (Edition 2021)
- **GUIライブラリ**: `egui` (0.27.2) / `eframe` (0.27.2)
- **非同期ランタイム**: `tokio` (1.52)
- **HTTPクライアント**: `reqwest` (0.12)
- **OAuth認証 (X用)**: `reqwest-oauth1` (0.3.0), `oauth1-request` (0.3.3)
- **シリアライズ**: `serde` (1.0), `serde_json` (1.0)
- **日付・時刻管理**: `chrono` (0.4) または `jiff` (0.2)

## 3. ファイル構成
プロジェクトは以下のファイル構成で復元する。
- `Cargo.toml`: 依存関係の定義
- `src/main.rs`: エントリーポイント、非同期ランタイムおよびeframeの起動
- `src/app.rs`: GUIの構築、イベントハンドリング、状態管理 (`eframe::App` の実装)
- `src/youtube.rs`: YouTube Data API v3 を用いた配信状態の取得処理
- `src/x.rs`: X API v2 (OAuth 1.0a) を用いたポスト投稿処理
- `settings.json`: APIキーや設定値の保存用
- `last_state.json`: 監視中の状態永続化用

---

## 4. 機能要件

### 4.1. 設定画面と保存機能
`settings.json` に保存される以下の設定項目をGUIから編集・保存できる。
- **YouTube API 設定**:
  - `YOUTUBE_API_KEY`: YouTube Data API v3 用キー
  - `CHANNEL_ID`: 監視対象のYouTubeチャンネルID (`UC...`)
- **X API 設定**:
  - `X_API_KEY` (Consumer Key)
  - `X_API_SECRET` (Consumer Secret)
  - `X_ACCESS_TOKEN`: 投稿アカウントのアクセスキー
  - `X_ACCESS_TOKEN_SECRET`: 投稿アカウントのアクセスシークレット
- **監視パラメータ**:
  - `CHECK_INTERVAL_SECONDS`: YouTube監視チェック間隔（秒）
  - `REMIND_INTERVAL_SECONDS`: 配信中リマインド投稿間隔（秒）
- **メッセージテンプレート**:
  - `MSG_START`: 配信開始時のポスト内容。 `{title}`, `{url}` を置換可能
  - `MSG_REMIND`: リマインド時のポスト内容。 `{title}`, `{url}`, `{elapsed_time}` を置換可能
  - `MSG_END`: 配信終了時のポスト内容。 `{title}` を置換可能

### 4.2. 接続テスト機能
設定されたAPIキーが有効か、実際に通信を行って確認する。
- YouTube: チャンネル情報を取得できるかテスト
- X: ダミーまたは認証テスト（APIの認証が通るか確認）

### 4.3. 状態管理と永続化 (`last_state.json`)
アプリの監視状態を `last_state.json` に記録し、クラッシュや再起動時に復元する。
- `phase`: 現在のフェーズ (`Idle`, `WaitingForStart`, `Streaming`, `WaitingForEnd`)
- `is_live`: 配信中かどうか
- `video_id`: 配信中の動画ID (URL生成用)
- `start_time`: 配信開始日時 (UNIXタイムスタンプ)
- `last_remind_time`: 最後にリマインドした日時 (UNIXタイムスタンプ)
- `start_tweet_id`: 開始ポストのID (スレッド化など将来用、またはNone)
- `last_remind_tweet_id`: 前回の監視状態
- `title`: 配信のタイトル

### 4.4. 監視ロジック
非同期タスクがバックグラウンドで動き、指定された秒数おきにYouTube APIをチェックする。

1. **開始待ち状態 (WaitingForStart)**:
   - YouTubeチャンネルがライブ配信を行っているかチェックする。
   - 配信が開始された（`is_live = true`）ことを検知すると、`MSG_START` に基づきXにポストし、`Streaming` 状態へ移行する。
2. **配信中状態 (Streaming)**:
   - 配信開始からの経過時間を計測する。
   - `REMIND_INTERVAL_SECONDS` を経過するごとに、`MSG_REMIND` に基づきリマインドをポストする。
   - 監視チェック時、もし配信が終了していたら `WaitingForEnd` に移行するか、または手動停止時に終了処理へ移行する。
3. **終了待ち状態 (WaitingForEnd)**:
   - YouTube配信が完全に稳定してオフラインになったことを確認。
   - `MSG_END` に基づき終了告知をポストし、`Idle` 状態へ戻る。

### 4.5. メッセージプレビュー機能
テンプレートに入力した文字が、実際にどのように展開されるかをリアルタイムで確認できるプレビュー表示欄を設ける。

---

## 5. UI（ユーザーインターフェース）要件
`egui` を使用し、以下の要素を配置する。
1. **API・チャンネル設定エリア**: 各APIキー、チャンネルID等の入力フィールド。
2. **監視・リマインド間隔設定エリア**: 数値入力。
3. **メッセージテンプレート設定エリア**: 各メッセージの入力欄。タグ（`{title}`, `{url}`, `{elapsed_time}`）の挿入を支援するクイックボタン。
4. **操作ボタンエリア**:
   - `💾 設定保存` ボタン
   - `🔍 接続テスト` ボタン
   - `▶ 監視開始` / `■ 停止` ボタン
5. **ステータス表示・ログエリア**:
   - 現在のフェーズ（待機中、配信検知待ち、配信中、終了処理中など）の視覚的な表示。
   - ログ出力（APIリクエスト結果、ポスト成功、エラー等の時系列ログ）。

---

## 改訂履歴
- 2026-07-09: 新規作成。バイナリ解析結果およびREADME.mdに基づき要件を策定。
