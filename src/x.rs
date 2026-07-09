use reqwest_oauth1::OAuthClientProvider;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct CreateTweetRequest {
    text: String,
}

#[derive(Deserialize)]
struct CreateTweetResponse {
    data: Option<TweetData>,
}

#[derive(Deserialize)]
struct TweetData {
    id: String,
}

pub async fn post_tweet(
    api_key: &str,
    api_secret: &str,
    access_token: &str,
    access_token_secret: &str,
    text: &str,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let secrets = reqwest_oauth1::Secrets::new(api_key, api_secret)
        .token(access_token, access_token_secret);

    let res = client
        .oauth1(secrets)
        .post("https://api.twitter.com/2/tweets")
        .json(&CreateTweetRequest {
            text: text.to_string(),
        })
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        return Err(format!("X API error (Status {}): {}", status, body));
    }

    let response_data: CreateTweetResponse = res
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    if let Some(data) = response_data.data {
        Ok(data.id)
    } else {
        Err("Response does not contain tweet ID".to_string())
    }
}

pub async fn test_connection(
    api_key: &str,
    api_secret: &str,
    access_token: &str,
    access_token_secret: &str,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let secrets = reqwest_oauth1::Secrets::new(api_key, api_secret)
        .token(access_token, access_token_secret);

    let res = client
        .oauth1(secrets)
        .get("https://api.twitter.com/2/users/me")
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        return Err(format!("X API Authentication failed (Status {}): {}", status, body));
    }

    #[derive(Deserialize)]
    struct UserResponse {
        data: Option<UserData>,
    }

    #[derive(Deserialize)]
    struct UserData {
        username: String,
        name: String,
    }

    let user_res: UserResponse = res
        .json()
        .await
        .map_err(|e| format!("Failed to parse user response: {}", e))?;

    if let Some(data) = user_res.data {
        Ok(format!("@{} ({})", data.username, data.name))
    } else {
        Err("Failed to get user data from response".to_string())
    }
}
