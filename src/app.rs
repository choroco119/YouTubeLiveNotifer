use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use serde::{Deserialize, Serialize};
use eframe::egui;

use crate::youtube;
use crate::x;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    #[serde(rename = "YOUTUBE_API_KEY")]
    pub youtube_api_key: String,
    #[serde(rename = "CHANNEL_ID")]
    pub channel_id: String,
    #[serde(rename = "X_API_KEY")]
    pub x_api_key: String,
    #[serde(rename = "X_API_SECRET")]
    pub x_api_secret: String,
    #[serde(rename = "X_ACCESS_TOKEN")]
    pub x_access_token: String,
    #[serde(rename = "X_ACCESS_TOKEN_SECRET")]
    pub x_access_token_secret: String,
    #[serde(rename = "CHECK_INTERVAL_SECONDS")]
    pub check_interval_seconds: String,
    #[serde(rename = "REMIND_INTERVAL_SECONDS")]
    pub remind_interval_seconds: String,
    #[serde(rename = "MSG_START")]
    pub msg_start: String,
    #[serde(rename = "MSG_REMIND")]
    pub msg_remind: String,
    #[serde(rename = "MSG_END")]
    pub msg_end: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum MonitorPhase {
    Idle,
    WaitingForStart,
    Streaming,
    WaitingForEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorState {
    pub phase: MonitorPhase,
    pub is_live: bool,
    pub video_id: Option<String>,
    pub start_time: Option<f64>,
    pub last_remind_time: Option<f64>,
    pub start_tweet_id: Option<String>,
    pub last_remind_tweet_id: Option<String>,
    pub title: Option<String>,
}

impl Default for MonitorState {
    fn default() -> Self {
        Self {
            phase: MonitorPhase::Idle,
            is_live: false,
            video_id: None,
            start_time: None,
            last_remind_time: None,
            start_tweet_id: None,
            last_remind_tweet_id: None,
            title: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTab {
    ApiSettings,
    MessageTemplates,
}

enum AppMessage {
    Log(String),
    StateChanged(MonitorState),
    ConnectionTestYoutubeResult(Result<String, String>),
    ConnectionTestXResult(Result<String, String>),
}

fn setup_custom_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    
    // Windowsのシステムフォントのパス
    let font_paths = [
        "C:\\Windows\\Fonts\\meiryo.ttc",
        "C:\\Windows\\Fonts\\msgothic.ttc",
        "C:\\Windows\\Fonts\\msyh.ttc",
    ];
    
    let mut font_data = None;
    for path in &font_paths {
        if let Ok(data) = std::fs::read(path) {
            font_data = Some(data);
            break;
        }
    }
    
    if let Some(data) = font_data {
        fonts.font_data.insert(
            "japanese".to_owned(),
            egui::FontData::from_owned(data),
        );
        
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "japanese".to_owned());
            
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("japanese".to_owned());
            
        ctx.set_fonts(fonts);
    }
}

pub struct NotifierApp {
    settings: AppSettings,
    state: MonitorState,
    active_tab: UiTab,
    
    logs: Vec<String>,
    youtube_test_status: String,
    x_test_status: String,
    testing_youtube: bool,
    testing_x: bool,
    
    tx: mpsc::Sender<AppMessage>,
    rx: mpsc::Receiver<AppMessage>,
    monitor_handle: Option<JoinHandle<()>>,
}

impl NotifierApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_custom_fonts(&cc.egui_ctx);
        
        let settings = load_settings();
        let state = load_state();
        
        let (tx, rx) = mpsc::channel(100);
        
        let mut app = Self {
            settings,
            state,
            active_tab: UiTab::ApiSettings,
            logs: Vec::new(),
            youtube_test_status: String::new(),
            x_test_status: String::new(),
            testing_youtube: false,
            testing_x: false,
            tx,
            rx,
            monitor_handle: None,
        };
        
        // 再起動時に前の状態が監視中だった場合、自動で監視タスクを再開する
        if app.state.phase != MonitorPhase::Idle {
            app.start_monitoring();
        } else {
            app.add_log("待機中...".to_string());
        }
        
        app
    }
    
    fn start_monitoring(&mut self) {
        if self.monitor_handle.is_some() {
            return;
        }
        
        let settings = self.settings.clone();
        let tx = self.tx.clone();
        
        self.add_log("バックグラウンド監視を開始します...".to_string());
        
        // 監視開始時にフェーズがIdleならWaitingForStartにする
        if self.state.phase == MonitorPhase::Idle {
            self.state.phase = MonitorPhase::WaitingForStart;
            save_state(&self.state);
        }
        
        let state_for_task = self.state.clone();
        let handle = tokio::spawn(async move {
            run_monitor_loop(settings, state_for_task, tx).await;
        });
        
        self.monitor_handle = Some(handle);
    }
    
    fn stop_monitoring(&mut self) {
        if let Some(handle) = self.monitor_handle.take() {
            handle.abort();
            self.add_log("監視タスクを停止しました。".to_string());
        }
        
        self.state = MonitorState::default();
        self.state.phase = MonitorPhase::Idle;
        save_state(&self.state);
    }
    
    fn add_log(&mut self, msg: String) {
        let time_str = chrono::Local::now().format("%H:%M:%S").to_string();
        self.logs.push(format!("[{}] {}", time_str, msg));
    }
}

fn load_settings() -> AppSettings {
    if let Ok(content) = std::fs::read_to_string("settings.json") {
        if let Ok(settings) = serde_json::from_str::<AppSettings>(&content) {
            return settings;
        }
    }
    
    AppSettings {
        check_interval_seconds: "300".to_string(),
        remind_interval_seconds: "3600".to_string(),
        msg_start: "🔴 配信開始！ {title} を配信中です！{url} #Live".to_string(),
        msg_remind: "✅ {elapsed_time} 経過！まだまだ配信中！{url}".to_string(),
        msg_end: "📢 「{title}」の配信が終了しました。ご視聴ありがとうございました！".to_string(),
        ..Default::default()
    }
}

fn save_settings(settings: &AppSettings) -> Result<(), std::io::Error> {
    let content = serde_json::to_string_pretty(settings)?;
    std::fs::write("settings.json", content)
}

fn load_state() -> MonitorState {
    if let Ok(content) = std::fs::read_to_string("last_state.json") {
        if let Ok(state) = serde_json::from_str::<MonitorState>(&content) {
            return state;
        }
    }
    MonitorState::default()
}

fn save_state(state: &MonitorState) {
    if let Ok(content) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write("last_state.json", content);
    }
}

async fn run_monitor_loop(
    settings: AppSettings,
    mut state: MonitorState,
    tx: mpsc::Sender<AppMessage>,
) {
    let check_interval_secs = settings.check_interval_seconds.parse::<u64>().unwrap_or(300);
    let remind_interval_secs = settings.remind_interval_seconds.parse::<u64>().unwrap_or(3600);
    
    // 初回はすぐにチェックし、その後はインターバルごと
    let mut interval = tokio::time::interval(Duration::from_secs(check_interval_secs));
    
    let _ = tx.send(AppMessage::Log("監視ループを開始しました。".to_string())).await;
    
    loop {
        interval.tick().await;
        
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
            
        match state.phase {
            MonitorPhase::Idle => {
                break;
            }
            MonitorPhase::WaitingForStart => {
                let _ = tx.send(AppMessage::Log("YouTube配信開始チェック中...".to_string())).await;
                match youtube::check_live_stream(&settings.youtube_api_key, &settings.channel_id).await {
                    Ok(Some(info)) => {
                        let _ = tx.send(AppMessage::Log(format!("配信開始を検知しました！ タイトル: {}", info.title))).await;
                        state.is_live = true;
                        state.video_id = Some(info.video_id.clone());
                        state.title = Some(info.title.clone());
                        state.start_time = Some(now_unix);
                        state.last_remind_time = Some(now_unix);
                        state.phase = MonitorPhase::Streaming;
                        
                        // Xに開始ポスト
                        let url = format!("https://www.youtube.com/watch?v={}", info.video_id);
                        let tweet_text = settings.msg_start
                            .replace("{title}", &info.title)
                            .replace("{url}", &url);
                        
                        let _ = tx.send(AppMessage::Log("Xへ配信開始をポスト中...".to_string())).await;
                        match x::post_tweet(
                            &settings.x_api_key,
                            &settings.x_api_secret,
                            &settings.x_access_token,
                            &settings.x_access_token_secret,
                            &tweet_text,
                        ).await {
                            Ok(id) => {
                                state.start_tweet_id = Some(id);
                                let _ = tx.send(AppMessage::Log("配信開始ポストが完了しました。".to_string())).await;
                            }
                            Err(e) => {
                                let _ = tx.send(AppMessage::Log(format!("開始ポストに失敗しました: {}", e))).await;
                            }
                        }
                        
                        let _ = tx.send(AppMessage::StateChanged(state.clone())).await;
                    }
                    Ok(None) => {
                        // 配信開始していない
                    }
                    Err(e) => {
                        let _ = tx.send(AppMessage::Log(format!("YouTube APIエラー: {}", e))).await;
                    }
                }
            }
            MonitorPhase::Streaming => {
                // リマインドチェック
                let last_remind = state.last_remind_time.unwrap_or(now_unix);
                if now_unix - last_remind >= remind_interval_secs as f64 {
                    let video_id = state.video_id.clone().unwrap_or_default();
                    let title = state.title.clone().unwrap_or_default();
                    let url = format!("https://www.youtube.com/watch?v={}", video_id);
                    
                    let start_t = state.start_time.unwrap_or(now_unix);
                    let total_elapsed = (now_unix - start_t) as u64;
                    let hours = total_elapsed / 3600;
                    let mins = (total_elapsed % 3600) / 60;
                    
                    let elapsed_str = if hours > 0 {
                        format!("{}時間{}分", hours, mins)
                    } else {
                        format!("{}分", mins)
                    };
                    
                    let tweet_text = settings.msg_remind
                        .replace("{title}", &title)
                        .replace("{url}", &url)
                        .replace("{elapsed_time}", &elapsed_str);
                        
                    let _ = tx.send(AppMessage::Log(format!("経過時間 {}。リマインドをポスト中...", elapsed_str))).await;
                    match x::post_tweet(
                        &settings.x_api_key,
                        &settings.x_api_secret,
                        &settings.x_access_token,
                        &settings.x_access_token_secret,
                        &tweet_text,
                    ).await {
                        Ok(id) => {
                            state.last_remind_tweet_id = Some(id);
                            state.last_remind_time = Some(now_unix);
                            let _ = tx.send(AppMessage::Log("リマインドポストが完了しました。".to_string())).await;
                        }
                        Err(e) => {
                            let _ = tx.send(AppMessage::Log(format!("リマインドポストに失敗しました: {}", e))).await;
                        }
                    }
                    
                    let _ = tx.send(AppMessage::StateChanged(state.clone())).await;
                }
                
                // 配信終了チェック
                let _ = tx.send(AppMessage::Log("YouTube配信終了チェック中...".to_string())).await;
                match youtube::check_live_stream(&settings.youtube_api_key, &settings.channel_id).await {
                    Ok(Some(info)) => {
                        // 配信継続中。タイトルなどの更新があれば状態更新
                        if state.title.as_ref() != Some(&info.title) {
                            state.title = Some(info.title);
                            let _ = tx.send(AppMessage::StateChanged(state.clone())).await;
                        }
                    }
                    Ok(None) => {
                        // 配信終了を検知
                        let _ = tx.send(AppMessage::Log("YouTube配信の終了を検知しました。終了フェーズへ移行します。".to_string())).await;
                        state.phase = MonitorPhase::WaitingForEnd;
                        let _ = tx.send(AppMessage::StateChanged(state.clone())).await;
                    }
                    Err(e) => {
                        let _ = tx.send(AppMessage::Log(format!("配信確認中にエラーが発生しました（スキップします）: {}", e))).await;
                    }
                }
            }
            MonitorPhase::WaitingForEnd => {
                let title = state.title.clone().unwrap_or_default();
                let tweet_text = settings.msg_end.replace("{title}", &title);
                
                let _ = tx.send(AppMessage::Log("Xへ配信終了をポスト中...".to_string())).await;
                match x::post_tweet(
                    &settings.x_api_key,
                    &settings.x_api_secret,
                    &settings.x_access_token,
                    &settings.x_access_token_secret,
                    &tweet_text,
                ).await {
                    Ok(_) => {
                        let _ = tx.send(AppMessage::Log("配信終了ポストが完了しました。".to_string())).await;
                    }
                    Err(e) => {
                        let _ = tx.send(AppMessage::Log(format!("終了ポストに失敗しました: {}", e))).await;
                    }
                }
                
                state = MonitorState::default();
                state.phase = MonitorPhase::Idle;
                let _ = tx.send(AppMessage::StateChanged(state.clone())).await;
                let _ = tx.send(AppMessage::Log("監視を終了し、待機状態に戻りました。".to_string())).await;
                break;
            }
        }
    }
}

impl eframe::App for NotifierApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 非同期メッセージの受信
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                AppMessage::Log(log) => {
                    self.add_log(log);
                }
                AppMessage::StateChanged(state) => {
                    self.state = state;
                    save_state(&self.state);
                }
                AppMessage::ConnectionTestYoutubeResult(res) => {
                    self.testing_youtube = false;
                    match res {
                        Ok(title) => self.youtube_test_status = format!("✅ 成功 (チャンネル: {})", title),
                        Err(e) => self.youtube_test_status = format!("❌ エラー: {}", e),
                    }
                }
                AppMessage::ConnectionTestXResult(res) => {
                    self.testing_x = false;
                    match res {
                        Ok(user) => self.x_test_status = format!("✅ 成功 (アカウント: {})", user),
                        Err(e) => self.x_test_status = format!("❌ エラー: {}", e),
                    }
                }
            }
        }

        // 監視中やテスト中は定期的に再描画を行って、UIの更新を促す
        if self.state.phase != MonitorPhase::Idle || self.testing_youtube || self.testing_x {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("YouTube Live Notifier for X");
            ui.add_space(6.0);

            // 1. ダッシュボード（ステータス ＆ 操作ボタン）
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label("現在の状態:");
                    let (phase_str, color) = match self.state.phase {
                        MonitorPhase::Idle => ("待機中 (Idle)", egui::Color32::GRAY),
                        MonitorPhase::WaitingForStart => ("配信開始待ち (Waiting)", egui::Color32::YELLOW),
                        MonitorPhase::Streaming => ("配信中 (Streaming)", egui::Color32::RED),
                        MonitorPhase::WaitingForEnd => ("配信終了待ち (Ending)", egui::Color32::from_rgb(255, 140, 0)),
                    };
                    ui.colored_label(color, phase_str);
                    
                    if self.state.phase == MonitorPhase::Streaming {
                        if let Some(start_t) = self.state.start_time {
                            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
                            let elapsed = (now - start_t) as u64;
                            let hours = elapsed / 3600;
                            let mins = (elapsed % 3600) / 60;
                            let secs = elapsed % 60;
                            ui.label(format!(" | 経過時間: {:02}:{:02}:{:02}", hours, mins, secs));
                        }
                    }
                    
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.state.phase == MonitorPhase::Idle {
                            if ui.add(egui::Button::new("▶ 監視開始").min_size(egui::vec2(100.0, 24.0))).clicked() {
                                self.start_monitoring();
                            }
                        } else {
                            if ui.add(egui::Button::new("■ 停止").min_size(egui::vec2(100.0, 24.0))).clicked() {
                                self.stop_monitoring();
                            }
                        }
                    });
                });
                
                if self.state.phase != MonitorPhase::Idle {
                    ui.separator();
                    if let Some(title) = &self.state.title {
                        ui.label(format!("配信タイトル: {}", title));
                    }
                    if let Some(vid) = &self.state.video_id {
                        ui.horizontal(|ui| {
                            ui.label("動画URL:");
                            ui.hyperlink(format!("https://www.youtube.com/watch?v={}", vid));
                        });
                    }
                }
            });
            ui.add_space(8.0);

            // 2. タブ切り替え
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, UiTab::ApiSettings, "🔑 API・チャンネル設定");
                ui.selectable_value(&mut self.active_tab, UiTab::MessageTemplates, "📝 投稿メッセージテンプレート");
            });
            ui.separator();
            ui.add_space(4.0);

            // 各タブの中身
            let tab_content_height = 200.0;
            egui::ScrollArea::vertical()
                .max_height(tab_content_height)
                .id_source("tab_content_scroll")
                .show(ui, |ui| {
                    match self.active_tab {
                        UiTab::ApiSettings => {
                            let input_width = ui.available_width() - 200.0;
                            egui::Grid::new("api_settings_grid")
                                .num_columns(2)
                                .spacing([40.0, 6.0])
                                .striped(true)
                                .show(ui, |ui| {

                                    ui.label("YouTube API Key:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.youtube_api_key).password(true).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("YouTube Channel ID:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.channel_id).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("X API Key:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.x_api_key).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("X API Secret:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.x_api_secret).password(true).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("X Access Token:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.x_access_token).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("X Access Token Secret:");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.x_access_token_secret).password(true).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("チェック間隔 (秒):");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.check_interval_seconds).desired_width(input_width));
                                    ui.end_row();

                                    ui.label("リマインド間隔 (秒):");
                                    ui.add(egui::TextEdit::singleline(&mut self.settings.remind_interval_seconds).desired_width(input_width));
                                    ui.end_row();
                                });
                            
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("💾 設定保存").clicked() {
                                    match save_settings(&self.settings) {
                                        Ok(_) => self.add_log("設定を保存しました。".to_string()),
                                        Err(e) => self.add_log(format!("設定の保存に失敗しました: {}", e)),
                                    }
                                }

                                if ui.button("🔍 YouTube 接続テスト").clicked() && !self.testing_youtube {
                                    self.testing_youtube = true;
                                    self.youtube_test_status = "接続テスト中...".to_string();
                                    let settings = self.settings.clone();
                                    let tx = self.tx.clone();
                                    tokio::spawn(async move {
                                        let res = youtube::test_connection(&settings.youtube_api_key, &settings.channel_id).await;
                                        let _ = tx.send(AppMessage::ConnectionTestYoutubeResult(res)).await;
                                    });
                                }
                                if !self.youtube_test_status.is_empty() {
                                    ui.label(&self.youtube_test_status);
                                }

                                if ui.button("🔍 X 接続テスト").clicked() && !self.testing_x {
                                    self.testing_x = true;
                                    self.x_test_status = "接続テスト中...".to_string();
                                    let settings = self.settings.clone();
                                    let tx = self.tx.clone();
                                    tokio::spawn(async move {
                                        let res = x::test_connection(
                                            &settings.x_api_key,
                                            &settings.x_api_secret,
                                            &settings.x_access_token,
                                            &settings.x_access_token_secret,
                                        ).await;
                                        let _ = tx.send(AppMessage::ConnectionTestXResult(res)).await;
                                    });
                                }
                                if !self.x_test_status.is_empty() {
                                    ui.label(&self.x_test_status);
                                }
                            });
                        }
                        UiTab::MessageTemplates => {
                            fn render_template_edit(
                                ui: &mut egui::Ui,
                                title_label: &str,
                                text: &mut String,
                                tags: &[&str],
                                preview_val: &str,
                            ) {
                                let id = ui.make_persistent_id(title_label);
                                ui.horizontal(|ui| {
                                    ui.label(title_label);
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        for &tag in tags {
                                            if ui.button(tag).clicked() {
                                                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                                                    if let Some(range) = state.cursor.char_range() {
                                                        let start = range.primary.index;
                                                        let end = range.secondary.index;
                                                        let min = start.min(end);
                                                        let max = start.max(end);
                                                        text.replace_range(min..max, tag);
                                                        let new_cursor = min + tag.chars().count();
                                                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_cursor))));
                                                        state.store(ui.ctx(), id);
                                                    } else {
                                                        text.push_str(tag);
                                                    }
                                                } else {
                                                    text.push_str(tag);
                                                }
                                            }
                                        }
                                        ui.label("タグ挿入:");
                                    });
                                });
                                ui.add(egui::TextEdit::multiline(text).id(id).desired_rows(2).desired_width(ui.available_width()));
                                
                                ui.small(format!("🔍 プレビュー: {}", preview_val));
                                ui.add_space(6.0);
                            }

                            let dummy_title = "【テスト配信】choroco119のゲーム実況！";
                            let dummy_url = "https://www.youtube.com/watch?v=zSUuyzfkKgM";
                            let dummy_elapsed = "1時間30分";

                            let preview_start = self.settings.msg_start
                                .replace("{title}", dummy_title)
                                .replace("{url}", dummy_url);
                            let preview_remind = self.settings.msg_remind
                                .replace("{title}", dummy_title)
                                .replace("{url}", dummy_url)
                                .replace("{elapsed_time}", dummy_elapsed);
                            let preview_end = self.settings.msg_end
                                .replace("{title}", dummy_title);

                            render_template_edit(
                                ui,
                                "配信開始時:",
                                &mut self.settings.msg_start,
                                &["{title}", "{url}"],
                                &preview_start,
                            );
                            
                            render_template_edit(
                                ui,
                                "配信継続（リマインド）中:",
                                &mut self.settings.msg_remind,
                                &["{title}", "{url}", "{elapsed_time}"],
                                &preview_remind,
                            );

                            render_template_edit(
                                ui,
                                "配信終了時:",
                                &mut self.settings.msg_end,
                                &["{title}"],
                                &preview_end,
                            );
                        }
                    }
                });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // 3. ログエリア
            ui.label("📊 動作ログ:");
            egui::ScrollArea::vertical().max_height(100.0).id_source("log_scroll").show(ui, |ui| {
                let mut log_text = self.logs.join("\n");
                ui.add(
                    egui::TextEdit::multiline(&mut log_text)
                        .desired_rows(5)
                        .desired_width(ui.available_width())
                        .font(egui::TextStyle::Monospace)
                        .interactive(false)
                );
            });
        });
    }
}
