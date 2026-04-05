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
