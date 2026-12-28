use reqwest::header::HeaderMap;
use reqwest::redirect::Policy;
use reqwest::{Client, ClientBuilder, Method, RequestBuilder, Response, StatusCode, Url};
use serde::Deserialize;
use std::time::Duration;

use crate::error::AppError;
use crate::models::{canonical_url, NtfyMessage};

/// REST timeouts: a dead server fails fast instead of hanging the UI.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);

pub const WRONG_CREDENTIALS: &str = "Wrong username, password or token";
pub const NO_TOPIC_ACCESS: &str = "No access to this topic";
pub const RATE_LIMITED: &str = "Rate limited by the server, retrying later";

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub struct NtfyAccount {
    /// Missing or `*` when the server has no user accounts (anonymous access).
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub subscriptions: Vec<NtfySubscription>,
    /// Private topic where the server announces account changes.
    #[serde(default)]
    pub sync_topic: Option<String>,
}

impl NtfyAccount {
    /// Whether the request was answered for a real account, not anonymously.
    pub fn is_signed_in(&self) -> bool {
        self.username
            .as_deref()
            .is_some_and(|u| !u.is_empty() && u != "*")
    }
}

#[derive(Debug, Deserialize)]
pub struct NtfySubscription {
    pub base_url: String,
    pub topic: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

/// Maps an HTTP status from the server to the error the user sees.
pub fn status_error(status: StatusCode, context: &str) -> AppError {
    match status {
        StatusCode::UNAUTHORIZED => AppError::Auth(WRONG_CREDENTIALS.to_string()),
        StatusCode::FORBIDDEN => AppError::Forbidden(NO_TOPIC_ACCESS.to_string()),
        StatusCode::TOO_MANY_REQUESTS => AppError::RateLimited(RATE_LIMITED.to_string()),
        _ => AppError::Connection(format!("{context}: server returned {status}")),
    }
}

/// Outcome of the server version check: ntfier needs ntfy 2.17 or newer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionCheck {
    Ok,
    TooOld,
    /// The server answered, but not in a way we recognize (HTTP status). Blocked like too old.
    Unknown(u16),
}

impl VersionCheck {
    /// Why the server can't be used, or `None` when it's supported.
    pub fn problem(self) -> Option<String> {
        match self {
            Self::Ok => None,
            Self::TooOld => Some(
                "This server runs ntfy older than 2.17. ntfier needs 2.17 or newer, so update the server."
                    .to_string(),
            ),
            Self::Unknown(status) => Some(format!(
                "Couldn't confirm this server runs ntfy 2.17 or newer (version check got HTTP {status}). ntfier needs 2.17 or newer."
            )),
        }
    }
}

/// Maps the answer to the `copy` action probe. Only 2.17+ knows the `copy` action,
/// so both versions reject the empty probe, with different texts.
/// Network errors, 429 and 5xx aren't results: the caller retries like any connection error.
pub fn classify_probe(status: StatusCode, body: &str) -> Result<VersionCheck, AppError> {
    match status {
        StatusCode::BAD_REQUEST if body.contains("parameter 'value' is required") => {
            Ok(VersionCheck::Ok)
        }
        StatusCode::BAD_REQUEST if body.contains("cannot be 'copy'") => Ok(VersionCheck::TooOld),
        StatusCode::UNAUTHORIZED => Err(AppError::Auth(WRONG_CREDENTIALS.to_string())),
        StatusCode::TOO_MANY_REQUESTS => Err(AppError::RateLimited(RATE_LIMITED.to_string())),
        s if s.is_server_error() => Err(AppError::Connection(format!(
            "Version check: server returned {s}"
        ))),
        s => Ok(VersionCheck::Unknown(s.as_u16())),
    }
}

/// Starts a client that sends a server's custom headers with every request. They can hold
/// secrets and reqwest would repeat them after a redirect (a proxy's login page is often on
/// another host), so with headers set only redirects within the server are followed.
pub fn client_builder(headers: HeaderMap) -> ClientBuilder {
    if headers.is_empty() {
        return Client::builder();
    }
    Client::builder()
        .default_headers(headers)
        .redirect(Policy::custom(|attempt| {
            let previous = attempt.previous();
            if previous.len() > 10 {
                attempt.error("too many redirects")
            } else if previous
                .first()
                .is_some_and(|first| is_same_server(first, attempt.url()))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
}

/// Same origin, or the same host upgraded from http to https.
fn is_same_server(from: &Url, to: &Url) -> bool {
    from.origin() == to.origin()
        || (from.scheme() == "http" && to.scheme() == "https" && from.host() == to.host())
}

pub struct NtfyClient {
    client: Client,
}

impl NtfyClient {
    /// `headers` are the server's custom headers, so a client only talks to that server.
    pub fn new(headers: HeaderMap) -> Result<Self, AppError> {
        let client = client_builder(headers)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .build()
            .map_err(|e| AppError::Connection(format!("Failed to create HTTP client: {e}")))?;

        Ok(Self { client })
    }

    fn request(&self, method: Method, url: &str, auth: Option<&str>) -> RequestBuilder {
        let request = self.client.request(method, url);
        match auth {
            Some(auth) => request.header(reqwest::header::AUTHORIZATION, auth),
            None => request,
        }
    }

    /// Sends a request and turns network failures and error statuses into `AppError`s.
    async fn send(request: RequestBuilder, context: &str) -> Result<Response, AppError> {
        let response = request.send().await.map_err(|e| {
            log::error!("{context}: {e}");
            AppError::Connection(format!("{context}: {e}"))
        })?;
        if response.status().is_success() {
            return Ok(response);
        }
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        log::error!("{context}: server returned {status}: {body}");
        Err(status_error(status, context))
    }

    /// Fetches the account (and its subscriptions) the credential belongs to.
    /// Works anonymously too; then the account has no username.
    pub async fn get_account(
        &self,
        server_url: &str,
        auth: Option<&str>,
    ) -> Result<NtfyAccount, AppError> {
        let url = format!("{server_url}/v1/account");
        let response = Self::send(
            self.request(Method::GET, &url, auth),
            &format!("Failed to reach {server_url}"),
        )
        .await?;

        response
            .json()
            .await
            .map_err(|e| AppError::Connection(format!("Unexpected account response: {e}")))
    }

    /// Checks the server runs ntfy 2.17+. `/v1/version` exists since 2.17 but is admin-only,
    /// so a 401 also means new enough; anything else falls back to the `copy` action probe.
    pub async fn check_server_version(
        &self,
        server_url: &str,
        auth: Option<&str>,
    ) -> Result<VersionCheck, AppError> {
        let url = format!("{server_url}/v1/version");
        let response = self
            .request(Method::GET, &url, auth)
            .send()
            .await
            .map_err(|e| AppError::Connection(format!("Failed to reach {server_url}: {e}")))?;
        match response.status() {
            StatusCode::OK | StatusCode::UNAUTHORIZED => Ok(VersionCheck::Ok),
            // Says nothing about the version, and the probe would only be refused too
            StatusCode::TOO_MANY_REQUESTS => Err(AppError::RateLimited(RATE_LIMITED.to_string())),
            s if s.is_server_error() => Err(AppError::Connection(format!(
                "Version check: server returned {s}"
            ))),
            _ => self.probe_copy_action(server_url, auth).await,
        }
    }

    /// Publishes an empty message with an invalid `copy` action to a random topic. Every
    /// version rejects it (nothing is published); the error text tells them apart.
    pub async fn probe_copy_action(
        &self,
        server_url: &str,
        auth: Option<&str>,
    ) -> Result<VersionCheck, AppError> {
        let url = format!(
            "{server_url}/ntfier-probe-{}",
            uuid::Uuid::new_v4().simple()
        );
        let response = self
            .request(Method::POST, &url, auth)
            .header("X-Actions", "copy, probe")
            .send()
            .await
            .map_err(|e| AppError::Connection(format!("Failed to reach {server_url}: {e}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        classify_probe(status, &body)
    }

    /// Checks the credential may read the topic (`GET /<topic>/auth`).
    pub async fn check_topic_access(
        &self,
        server_url: &str,
        topic: &str,
        auth: Option<&str>,
    ) -> Result<(), AppError> {
        let url = format!("{server_url}/{topic}/auth");
        match Self::send(
            self.request(Method::GET, &url, auth),
            "Failed to check the topic",
        )
        .await
        {
            Err(AppError::Auth(_) | AppError::Forbidden(_)) => Err(AppError::Forbidden(
                "No read access to this topic".to_string(),
            )),
            result => result.map(|_| ()),
        }
    }

    /// Adds a topic to the account's subscription list. Already there (409) counts as done.
    pub async fn add_account_subscription(
        &self,
        server_url: &str,
        auth: &str,
        topic: &str,
        display_name: Option<&str>,
    ) -> Result<(), AppError> {
        let url = format!("{server_url}/v1/account/subscription");
        let request = self
            .request(Method::POST, &url, Some(auth))
            .json(&serde_json::json!({
                "base_url": server_url,
                "topic": topic,
                "display_name": display_name,
            }));
        let context = "Failed to add the topic to your ntfy account";
        let response = request
            .send()
            .await
            .map_err(|e| AppError::Connection(format!("{context}: {e}")))?;
        let status = response.status();
        if status.is_success() || status == StatusCode::CONFLICT {
            Ok(())
        } else {
            Err(status_error(status, context))
        }
    }

    /// Removes a topic from the account. The account may store the server URL in any
    /// form, so every entry whose canonical URL matches goes.
    pub async fn remove_account_subscription(
        &self,
        server_url: &str,
        auth: &str,
        topic: &str,
    ) -> Result<(), AppError> {
        let account = self.get_account(server_url, Some(auth)).await?;
        let url = format!("{server_url}/v1/account/subscription");
        for entry in account.subscriptions.iter().filter(|s| {
            s.topic == topic && canonical_url(&s.base_url).ok().as_deref() == Some(server_url)
        }) {
            let request = self
                .request(Method::DELETE, &url, Some(auth))
                .header("X-BaseURL", &entry.base_url)
                .header("X-Topic", &entry.topic);
            Self::send(request, "Failed to remove the topic from your ntfy account").await?;
        }
        Ok(())
    }

    /// Deletes a message (all versions of its sequence) on the server.
    pub async fn delete_message(
        &self,
        server_url: &str,
        topic: &str,
        sequence_id: &str,
        auth: Option<&str>,
    ) -> Result<(), AppError> {
        let url = format!("{server_url}/{topic}/{sequence_id}");
        log::info!("Deleting message from: {url}");
        Self::send(
            self.request(Method::DELETE, &url, auth),
            "Failed to delete message",
        )
        .await?;
        Ok(())
    }

    /// Clears a message on the server: every subscriber marks its sequence read.
    pub async fn clear_message(
        &self,
        server_url: &str,
        topic: &str,
        sequence_id: &str,
        auth: Option<&str>,
    ) -> Result<(), AppError> {
        let url = format!("{server_url}/{topic}/{sequence_id}/clear");
        Self::send(
            self.request(Method::PUT, &url, auth),
            "Failed to mark the message read",
        )
        .await?;
        Ok(())
    }

    /// Polls a topic for messages since `since` (ntfy seconds, inclusive), or all cached
    /// messages when `None`. Returns every event; the receive path picks the messages.
    pub async fn get_messages(
        &self,
        server_url: &str,
        topic: &str,
        since: Option<i64>,
        auth: Option<&str>,
    ) -> Result<Vec<NtfyMessage>, AppError> {
        let since = since.map_or_else(|| "all".to_string(), |t| t.to_string());
        let url = format!("{server_url}/{topic}/json?poll=1&since={since}");
        log::info!("Fetching messages from: {url}");

        let response = Self::send(
            self.request(Method::GET, &url, auth),
            "Failed to fetch messages",
        )
        .await?;

        // The server keeps the newest messages that fit and drops older ones, so there's
        // nothing to page back to; only a huge `since=all` replay hits this.
        if response.headers().contains_key("x-messages-truncated") {
            log::warn!("{server_url}/{topic}: server dropped older messages from this poll");
        }

        let text = response
            .text()
            .await
            .map_err(|e| AppError::Connection(format!("Failed to read response: {e}")))?;

        // ntfy returns newline-delimited JSON
        Ok(text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| {
                serde_json::from_str::<NtfyMessage>(line)
                    .map_err(|e| log::warn!("Failed to parse message: {e} - line: {line}"))
                    .ok()
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ServerConfig;
    use crate::services::test_server;

    fn server(username: Option<&str>, password: Option<&str>, token: Option<&str>) -> ServerConfig {
        ServerConfig {
            url: test_server::url().unwrap_or_default(),
            username: username.map(str::to_string),
            password: password.map(str::to_string),
            token: token.map(str::to_string),
            is_default: false,
            headers: vec![],
        }
    }

    #[tokio::test]
    async fn account_with_password_token_and_wrong_password() {
        let Some(url) = test_server::url() else {
            return;
        };
        let client = NtfyClient::new(HeaderMap::new()).unwrap();

        for config in [
            server(Some(test_server::USER), Some(test_server::PASS), None),
            server(None, None, Some(test_server::TOKEN)),
        ] {
            let account = client
                .get_account(&url, config.auth_header().as_deref())
                .await
                .unwrap();
            assert!(account.is_signed_in());
            assert_eq!(account.username.as_deref(), Some(test_server::USER));
        }

        let wrong = server(Some(test_server::USER), Some("nope"), None);
        let err = client
            .get_account(&url, wrong.auth_header().as_deref())
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Auth(_)), "{err:?}");

        let anonymous = client.get_account(&url, None).await.unwrap();
        assert!(!anonymous.is_signed_in());
    }

    /// Answers one HTTP request with `response` and returns what was asked.
    async fn serve_once(listener: tokio::net::TcpListener, response: String) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = vec![0; 4096];
        let n = socket.read(&mut request).await.unwrap();
        socket.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8_lossy(&request[..n]).to_lowercase()
    }

    #[tokio::test]
    async fn custom_headers_are_sent_but_not_to_a_redirect_elsewhere() {
        test_server::install_tls_provider();
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let redirect = format!(
            "HTTP/1.1 302 Found\r\nLocation: http://{}/login\r\nContent-Length: 0\r\n\r\n",
            other.local_addr().unwrap()
        );
        let mut headers = HeaderMap::new();
        headers.insert("x-proxy-secret", "hunter2".parse().unwrap());
        let client = NtfyClient::new(headers).unwrap();

        let (request, result) =
            tokio::join!(serve_once(server, redirect), client.get_account(&url, None));
        assert!(request.contains("x-proxy-secret: hunter2"), "{request}");
        assert!(result.is_err());
        let contacted = tokio::time::timeout(Duration::from_millis(200), other.accept()).await;
        assert!(contacted.is_err(), "followed the redirect");
    }

    #[test]
    fn redirects_stay_on_the_server() {
        let same = |a: &str, b: &str| is_same_server(&a.parse().unwrap(), &b.parse().unwrap());
        assert!(same("https://a.io/x", "https://a.io/y"));
        assert!(same("http://a.io/x", "https://a.io/x"));
        assert!(!same("https://a.io/x", "http://a.io/x"));
        assert!(!same("https://a.io/x", "https://login.a.io/x"));
        assert!(!same("https://a.io/x", "https://a.io:8443/x"));
    }

    #[test]
    fn probe_answers_map_to_results() {
        let new = r#"{"error":"invalid request: actions invalid; parameter 'value' is required for action 'copy'"}"#;
        let old = r#"{"error":"invalid request: actions invalid; parameter 'action' cannot be 'copy', valid values are 'view', 'broadcast' and 'http'"}"#;
        assert_eq!(
            classify_probe(StatusCode::BAD_REQUEST, new).unwrap(),
            VersionCheck::Ok
        );
        assert_eq!(
            classify_probe(StatusCode::BAD_REQUEST, old).unwrap(),
            VersionCheck::TooOld
        );
        assert_eq!(
            classify_probe(StatusCode::BAD_REQUEST, "something else").unwrap(),
            VersionCheck::Unknown(400)
        );
        assert_eq!(
            classify_probe(StatusCode::FORBIDDEN, "").unwrap(),
            VersionCheck::Unknown(403)
        );
        assert!(matches!(
            classify_probe(StatusCode::UNAUTHORIZED, ""),
            Err(AppError::Auth(_))
        ));
        assert!(matches!(
            classify_probe(StatusCode::BAD_GATEWAY, ""),
            Err(AppError::Connection(_))
        ));
        // Being rate limited must not mark the server as unsupported
        assert!(matches!(
            classify_probe(StatusCode::TOO_MANY_REQUESTS, ""),
            Err(AppError::RateLimited(_))
        ));
    }

    #[tokio::test]
    async fn version_check_tells_new_from_old() {
        let (Some(new), Some(old)) = (test_server::url(), test_server::old_url()) else {
            return;
        };
        let client = NtfyClient::new(HeaderMap::new()).unwrap();
        let auth = server(Some(test_server::USER), Some(test_server::PASS), None).auth_header();

        assert_eq!(
            client.check_server_version(&new, None).await.unwrap(),
            VersionCheck::Ok
        );
        assert_eq!(
            client
                .probe_copy_action(&new, auth.as_deref())
                .await
                .unwrap(),
            VersionCheck::Ok
        );
        assert_eq!(
            client.check_server_version(&old, None).await.unwrap(),
            VersionCheck::TooOld
        );
    }

    #[tokio::test]
    async fn account_subscription_push() {
        let Some(url) = test_server::url() else {
            return;
        };
        let client = NtfyClient::new(HeaderMap::new()).unwrap();
        let auth = server(None, None, Some(test_server::TOKEN))
            .auth_header()
            .unwrap();
        let topic = test_server::unique_topic("acct");
        let listed = |account: NtfyAccount| account.subscriptions.iter().any(|s| s.topic == topic);

        // Adding twice is fine (409 counts as done)
        for _ in 0..2 {
            client
                .add_account_subscription(&url, &auth, &topic, Some("Name"))
                .await
                .unwrap();
        }
        assert!(listed(client.get_account(&url, Some(&auth)).await.unwrap()));

        client
            .remove_account_subscription(&url, &auth, &topic)
            .await
            .unwrap();
        assert!(!listed(
            client.get_account(&url, Some(&auth)).await.unwrap()
        ));
    }

    #[tokio::test]
    async fn topic_access_check() {
        let Some(url) = test_server::url() else {
            return;
        };
        let client = NtfyClient::new(HeaderMap::new()).unwrap();
        let auth = server(None, None, Some(test_server::TOKEN)).auth_header();
        client
            .check_topic_access(&url, "readable", auth.as_deref())
            .await
            .unwrap();
        let err = client
            .check_topic_access(&url, test_server::LOCKED_TOPIC, auth.as_deref())
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)), "{err:?}");
    }

    #[tokio::test]
    async fn clear_reaches_subscribers_and_needs_write_access() {
        let Some(url) = test_server::url() else {
            return;
        };
        let topic = test_server::unique_topic("clear");
        let published = test_server::publish(&url, &topic, "hi", &[]).await;
        let id = published["id"].as_str().unwrap();
        let client = NtfyClient::new(HeaderMap::new()).unwrap();
        let auth = server(None, None, Some(test_server::TOKEN)).auth_header();

        // Anonymous visitors can only read
        let err = client.clear_message(&url, &topic, id, None).await;
        assert!(matches!(err, Err(AppError::Forbidden(_))), "{err:?}");

        client
            .clear_message(&url, &topic, id, auth.as_deref())
            .await
            .unwrap();
        let got = client.get_messages(&url, &topic, None, None).await.unwrap();
        let clear = got.iter().find(|m| m.event == "message_clear").unwrap();
        assert_eq!(clear.sequence_id(), id);
    }

    #[tokio::test]
    async fn locked_topic_is_forbidden() {
        let Some(url) = test_server::url() else {
            return;
        };
        let config = server(Some(test_server::USER), Some(test_server::PASS), None);
        let err = NtfyClient::new(HeaderMap::new())
            .unwrap()
            .get_messages(
                &url,
                test_server::LOCKED_TOPIC,
                None,
                config.auth_header().as_deref(),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)), "{err:?}");
    }
}
