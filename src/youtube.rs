use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveStreamInfo {
    pub video_id: String,
    pub title: String,
}

pub async fn check_live_stream(
    api_key: &str,
    channel_id: &str,
) -> Result<Option<LiveStreamInfo>, String> {
    let client = reqwest::Client::new();
    let url = "https://www.googleapis.com/youtube/v3/search";
    
    let res = client
        .get(url)
        .query(&[
            ("part", "snippet"),
            ("channelId", channel_id),
            ("type", "video"),
            ("eventType", "live"),
            ("key", api_key),
        ])
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let err_text = res.text().await.unwrap_or_default();
        return Err(format!("YouTube Search API error (Status {}): {}", status, err_text));
    }

    #[derive(Deserialize)]
    struct SearchResponse {
        items: Vec<SearchItem>,
    }

    #[derive(Deserialize)]
    struct SearchItem {
        id: VideoId,
        snippet: Snippet,
    }

    #[derive(Deserialize)]
    struct VideoId {
        #[serde(rename = "videoId")]
        video_id: String,
    }

    #[derive(Deserialize)]
    struct Snippet {
        title: String,
    }

    let search_res: SearchResponse = res
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;
        
    if let Some(item) = search_res.items.into_iter().next() {
        Ok(Some(LiveStreamInfo {
            video_id: item.id.video_id,
            title: item.snippet.title,
        }))
    } else {
        Ok(None)
    }
}

pub async fn test_connection(api_key: &str, channel_id: &str) -> Result<String, String> {
    let client = reqwest::Client::new();
    let url = "https://www.googleapis.com/youtube/v3/channels";
    
    let res = client
        .get(url)
        .query(&[
            ("part", "snippet"),
            ("id", channel_id),
            ("key", api_key),
        ])
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        return Err(format!("API error (Status {}): {}", status, body));
    }

    #[derive(Deserialize)]
    struct ChannelResponse {
        items: Option<Vec<ChannelItem>>,
    }

    #[derive(Deserialize)]
    struct ChannelItem {
        snippet: ChannelSnippet,
    }

    #[derive(Deserialize)]
    struct ChannelSnippet {
        title: String,
    }

    let channel_res: ChannelResponse = res
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    if let Some(items) = channel_res.items {
        if let Some(channel) = items.into_iter().next() {
            return Ok(channel.snippet.title);
        }
    }

    Err("Channel not found. Check Channel ID.".to_string())
}
