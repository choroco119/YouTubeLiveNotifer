# 計画書 (Plan.md)

## 目的
Xに投稿するYouTubeライブ配信のURLフォーマットを、一番見栄えがよく文字数も節約できるYouTube公式の短縮URL形式 `https://youtu.be/{video_id}` に変更する。

## 手順
1. **ソースコードの修正 (src/app.rs)**
   - 配信URL生成箇所およびプレビュー用のダミーURL、画面上のハイパーリンク箇所を `https://youtu.be/{video_id}` に置換する。
2. **リリースビルド**
   - リビルドを行い、成果物 `dist/youtube_x_notifier.exe` を更新する。
3. **検証**
   - プレビュー時のダミーURLや、接続テスト時のログ等に表示されるURLが `youtu.be/` になっていることを確認。
