# Sagewai Rust Client

Official Rust client for the [Sagewai](https://sagewai.ai) agent infrastructure platform.

Sagewai's official client libraries exist to make integration seamless for developers in every language. They provide typed interfaces, proper authentication (API key, JWT, OAuth), error handling, and streaming support -- so you can build on Sagewai without needing to work directly with HTTP endpoints.


## Install

```toml
[dependencies]
sagewai = "0.1"
tokio = { version = "1", features = ["full"] }
```

Requires Rust 1.85+ (edition 2024).


## Quick Start

```rust
use sagewai::SagewaiClient;

#[tokio::main]
async fn main() -> Result<(), sagewai::Error> {
    let client = SagewaiClient::builder()
        .base_url("http://localhost:8100")
        .api_key("sk-harness-...")
        .build()?;

    let response = client
        .chat("gpt-4o")
        .message("user", "What is Sagewai?")
        .send()
        .await?;

    println!("{}", response.content);
    Ok(())
}
```

## Streaming

```rust
let mut stream = client
    .chat("claude-sonnet-4-5-20250929")
    .message("user", "Explain binary search")
    .stream()
    .await?;

while let Some(chunk) = stream.next().await {
    print!("{}", chunk?.delta);
}
```

## API

### Harness (LLM Proxy)

```rust
let response = client.chat("gpt-4o").message("user", "Hello").send().await?;
let stream = client.chat("gpt-4o").message("user", "Hello").stream().await?;
let models = client.list_models().await?;
```

### Registry (Agent Governance)

```rust
let agents = client.list_agents().await?;
let agent = client.get_agent("support-agent").await?;
client.update_agent_config("support-agent", &config).await?;
```

### Observatory (Cost Tracking)

```rust
let spend = client.get_spend().org_id("acme-corp").send().await?;
let breakdown = client.get_spend_breakdown().org_id("acme-corp").send().await?;
let events = client.get_audit_log().limit(100).send().await?;
let runs = client.list_runs().agent_name("support-agent").send().await?;
```

### Gateway (Token Management)

```rust
let token = client.create_token("support-agent", "admin").await?;
let tokens = client.list_tokens().await?;
client.revoke_token(&token.token_id).await?;
```

## Error Handling

```rust
use sagewai::{Error, ApiError};

match client.chat("gpt-4o").message("user", "Hi").send().await {
    Ok(response) => println!("{}", response.content),
    Err(Error::Api(e)) => eprintln!("API error {}: {}", e.status, e.message),
    Err(Error::Network(e)) => eprintln!("Network error: {}", e),
    Err(e) => eprintln!("Error: {}", e),
}
```


## Architecture & security model

This client is a **thin wrapper** over the Sagewai REST API. It does
not execute workflows itself — it submits enqueue requests to a
Sagewai control plane and queries run status. The server's worker
fleet does the actual work.

### Two credential tiers

Sagewai separates credentials into two tiers:

- **Tier-1 (orchestration)** — the LLM key the Sagewai Agent uses
  for planning and dispatch. Lives on the worker process. Operators
  manage it with their existing infrastructure. **Clients never see
  Tier-1 keys.**
- **Tier-2 (user-task)** — per-customer credentials (Anthropic API
  keys, GitHub tokens, AWS keys, customer database URLs) that CLI
  agents and tools use inside the sandbox. **Clients never see
  Tier-2 plaintext either** — clients only reference Sealed Identity
  profiles by name (`security_profile_ref`).

Your client code holds the Sagewai server's API key (which
authenticates it to the control plane) and a list of Sealed Identity
profile names. It never holds the credentials those profiles contain.

For the full architecture model — five execution modes (0 / 1 / 2 /
3 / 3b), the trust boundary, audit and revocation primitives — see:

- <https://docs.sagewai.ai/docs/architecture> — user-facing
- <https://github.com/sagewai/platform/tree/main/docs/architecture> — canonical contract

### Enqueue API surface

A workflow run is enqueued with:

- `input_data` — the workflow input
- `execution_mode` — Mode 0 (Bare) / 1 (Sandboxed) / 2 (Identity) /
  3 (Full + CLI agent) / 3b (Full + JIT callback, planned)
- `security_profile_ref` (optional) — name of the Sealed Identity
  profile to inject into the sandbox at start
- `artifact_destination` (optional, Mode 3+) — where CLI agent
  output goes (GitHub repo, S3 bucket, mounted folder)

This client may not yet expose all of these fields. See the
[client-libraries tracking issue](https://github.com/sagewai/platform/issues/166)
for rollout status across all 17 wrapper repos.

## Pillar Examples

### SDK Pillar -- Create and chat with an agent

```rust
let client = SagewaiClient::new("http://localhost:8100", "sk-...")?;

let response = client.chat(&ChatRequest {
    model: "gpt-4o".into(),
    messages: vec![
        ChatMessage { role: "system".into(), content: "You are a legal contract analyst.".into() },
        ChatMessage { role: "user".into(), content: "Summarize the key risks in this NDA.".into() },
    ],
    max_tokens: Some(1024),
    temperature: None,
}).await?;

println!("Response: {}", response.content);
println!("Tokens: {}", response.usage.total_tokens);
```

### Harness Pillar -- Cost governance

```rust
let spend = client.get_spend(Some("acme-corp")).await?;
println!("Monthly spend: ${:.2}", spend.monthly_usd);
```

### Registry Pillar -- Discover agents

```rust
let agents = client.list_agents().await?;
for a in &agents {
    println!("{} ({}) -- {:?}", a.name, a.model, a.capabilities);
}
let detail = client.get_agent("support-agent").await?;
println!("Total runs: {}, Tools: {:?}", detail.total_runs, detail.tools);
```

## Documentation

- [Sagewai Docs](https://docs.sagewai.ai)
- [OpenAPI Spec](https://github.com/sagewai/sagewai/blob/main/openapi/sagewai.yaml)
- [GitHub](https://github.com/sagewai/sagewai)

## License

AGPL-3.0. See [LICENSE](https://github.com/sagewai/sagewai/blob/main/LICENSE).

Built by [Ali Arda Diri](https://sagecurator.com)(https://sagewai.ai).
