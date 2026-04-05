// Sagewai Rust Client
//
// Official thin API client for the Sagewai agent infrastructure platform.
// Calls the Sagewai REST API — does NOT embed the full Python SDK.
//
// License: AGPL-3.0
// Docs: https://docs.sagewai.ai
// OpenAPI: https://github.com/sagecurator/atelier/blob/main/packages/sagewai/openapi/sagewai.yaml

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by the Sagewai client.
#[derive(Error, Debug)]
pub enum Error {
    #[error("API error {status}: {message}")]
    Api { status: u16, message: String },

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// A message in a chat conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Request body for chat completions.
#[derive(Debug, Clone, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

/// Response from a chat completion.
#[derive(Debug, Clone, Deserialize)]
pub struct ChatResponse {
    pub id: String,
    pub model: String,
    pub content: String,
    pub usage: Usage,
}

/// Token usage statistics.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Summary of a registered agent.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentSummary {
    pub name: String,
    pub model: String,
    pub capabilities: Vec<String>,
    pub strategy: Option<String>,
}

/// Full detail for a registered agent.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentDetail {
    pub name: String,
    pub model: String,
    pub capabilities: Vec<String>,
    pub strategy: Option<String>,
    pub system_prompt: Option<String>,
    pub max_iterations: Option<u32>,
    pub tools: Vec<String>,
    pub total_runs: u64,
    pub tags: Vec<String>,
}

/// Access token info.
#[derive(Debug, Clone, Deserialize)]
pub struct TokenInfo {
    pub token_id: String,
    pub agent_name: String,
    pub grantor_id: String,
    pub scopes: Vec<String>,
    pub status: String,
    pub created_at: String,
    pub expires_at: Option<String>,
}

/// Response when creating a new token.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateTokenResponse {
    pub token: String,
    pub token_id: String,
    pub agent_name: String,
}

/// Spend tracking summary.
#[derive(Debug, Clone, Deserialize)]
pub struct SpendSummary {
    pub daily_usd: f64,
    pub monthly_usd: f64,
    pub total_usd: f64,
    pub total_requests: u64,
    pub total_tokens: u64,
}

/// Authentication method for the Sagewai client.
pub enum Auth {
    /// API key sent via X-API-Key header.
    ApiKey(String),
    /// JWT token sent via Authorization: Bearer header.
    Jwt(String),
    /// OAuth access token sent via Authorization: Bearer header.
    OAuth { access_token: String },
}

/// Sagewai API client.
pub struct SagewaiClient {
    base_url: String,
    http: reqwest::Client,
    headers: HeaderMap,
}

impl SagewaiClient {
    /// Create a new client with API key authentication (most common).
    pub fn new(base_url: &str, api_key: &str) -> Result<Self, Error> {
        Self::with_auth(base_url, Auth::ApiKey(api_key.to_string()))
    }

    /// Create a new client with a specific authentication method.
    pub fn with_auth(base_url: &str, auth: Auth) -> Result<Self, Error> {
        let mut headers = HeaderMap::new();

        match &auth {
            Auth::ApiKey(key) => {
                headers.insert(
                    "X-API-Key",
                    HeaderValue::from_str(key).map_err(|e| Error::Api {
                        status: 0,
                        message: format!("Invalid API key: {}", e),
                    })?,
                );
            }
            Auth::Jwt(token) | Auth::OAuth { access_token: token } => {
                let auth_value = format!("Bearer {}", token);
                headers.insert(
                    AUTHORIZATION,
                    HeaderValue::from_str(&auth_value).map_err(|e| Error::Api {
                        status: 0,
                        message: format!("Invalid token: {}", e),
                    })?,
                );
            }
        }

        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
            headers,
        })
    }

    // ── Harness (LLM Proxy) ─────────────────────────────────

    /// Send a chat completion through the Sagewai harness.
    pub async fn chat(&self, request: &ChatRequest) -> Result<ChatResponse, Error> {
        #[derive(Deserialize)]
        struct RawResponse {
            id: String,
            model: String,
            choices: Vec<RawChoice>,
            usage: Option<Usage>,
        }
        #[derive(Deserialize)]
        struct RawChoice {
            message: ChatMessage,
        }

        let raw: RawResponse = self.post("/v1/chat/completions", request).await?;
        let content = raw
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        Ok(ChatResponse {
            id: raw.id,
            model: raw.model,
            content,
            usage: raw.usage.unwrap_or_default(),
        })
    }

    /// List available models from the harness.
    pub async fn list_models(&self) -> Result<Vec<String>, Error> {
        #[derive(Deserialize)]
        struct ModelList {
            data: Vec<ModelInfo>,
        }
        #[derive(Deserialize)]
        struct ModelInfo {
            id: String,
        }

        let list: ModelList = self.get("/v1/models").await?;
        Ok(list.data.into_iter().map(|m| m.id).collect())
    }

    // ── Registry (Agent Governance) ─────────────────────────

    /// List all registered agents.
    pub async fn list_agents(&self) -> Result<Vec<AgentSummary>, Error> {
        self.get("/admin/agents").await
    }

    /// Get full detail for a specific agent.
    pub async fn get_agent(&self, name: &str) -> Result<AgentDetail, Error> {
        let encoded = urlencoding::encode(name);
        self.get(&format!("/admin/agents/{}", encoded)).await
    }

    // ── Observatory (Cost Tracking) ─────────────────────────

    /// Get spend summary.
    pub async fn get_spend(&self, org_id: Option<&str>) -> Result<SpendSummary, Error> {
        let path = match org_id {
            Some(id) => format!("/api/v1/harness/spend?org_id={}", urlencoding::encode(id)),
            None => "/api/v1/harness/spend".to_string(),
        };
        self.get(&path).await
    }

    /// Get cost breakdown by model.
    pub async fn get_spend_breakdown(
        &self,
        org_id: Option<&str>,
    ) -> Result<std::collections::HashMap<String, serde_json::Value>, Error> {
        let path = match org_id {
            Some(id) => format!(
                "/api/v1/harness/spend/breakdown?org_id={}",
                urlencoding::encode(id)
            ),
            None => "/api/v1/harness/spend/breakdown".to_string(),
        };
        self.get(&path).await
    }

    // ── Gateway (Token Management) ──────────────────────────

    /// Create an access token for an agent.
    pub async fn create_token(
        &self,
        agent_name: &str,
        grantor_id: &str,
    ) -> Result<CreateTokenResponse, Error> {
        #[derive(Serialize)]
        struct Req<'a> {
            agent_name: &'a str,
            grantor_id: &'a str,
        }
        self.post("/gateway/tokens", &Req { agent_name, grantor_id }).await
    }

    /// List access tokens.
    pub async fn list_tokens(&self, agent_name: Option<&str>) -> Result<Vec<TokenInfo>, Error> {
        let path = match agent_name {
            Some(name) => format!("/gateway/tokens?agent_name={}", urlencoding::encode(name)),
            None => "/gateway/tokens".to_string(),
        };
        self.get(&path).await
    }

    /// Revoke an access token.
    pub async fn revoke_token(&self, token_id: &str) -> Result<(), Error> {
        let path = format!("/gateway/tokens/{}/revoke", urlencoding::encode(token_id));
        let _: serde_json::Value = self.post(&path, &()).await?;
        Ok(())
    }

    // ── Health ──────────────────────────────────────────────

    /// Check if the Sagewai server is healthy.
    pub async fn health(&self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct HealthResponse {
            status: String,
        }
        let resp: HealthResponse = self.get("/health").await?;
        Ok(resp.status)
    }

    // ── HTTP helpers ────────────────────────────────────────

    async fn get<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, Error> {
        let resp = self
            .http
            .get(format!("{}{}", self.base_url, path))
            .headers(self.headers.clone())
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let message = resp.text().await.unwrap_or_default();
            return Err(Error::Api { status, message });
        }

        Ok(resp.json().await?)
    }

    async fn post<B: Serialize, T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Error> {
        // .json(body) automatically sets Content-Type: application/json
        let resp = self
            .http
            .post(format!("{}{}", self.base_url, path))
            .headers(self.headers.clone())
            .json(body)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let message = resp.text().await.unwrap_or_default();
            return Err(Error::Api { status, message });
        }

        Ok(resp.json().await?)
    }
}
