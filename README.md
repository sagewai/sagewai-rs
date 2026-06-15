# Sagewai Rust Client

Official Rust client for the [Sagewai](https://sagewai.ai) agent infrastructure platform.

This is a **thin RPC wrapper**. It does not execute work — it submits enqueue requests to a Sagewai control plane and queries run status. The worker fleet is the only executor; the wrapper never holds Tier-2 secrets.

> Architecture: see [runtime topology](https://docs.sagewai.ai/docs/architecture/runtime-topology), [security tiers](https://docs.sagewai.ai/docs/architecture/security-tiers), [execution modes](https://docs.sagewai.ai/docs/architecture/execution-modes), [execution backends](https://docs.sagewai.ai/docs/architecture/sandbox-backends). Those docs are the contract.

## Security model

Sagewai has two credential tiers (see [security-tiers.md](https://docs.sagewai.ai/docs/architecture/security-tiers)). The wrapper sees **neither** in plaintext:

- **Tier 1** — orchestration keys, in worker process env. The wrapper never references these.
- **Tier 2** — user-task keys (Claude Code, GitHub tokens, AWS), in the sandbox's environment variables only. The wrapper only references Sealed *profile refs* (e.g. `acme-prod`).

`WorkflowRun.effective_env_keys` and `effective_secret_keys` are **names only** — never values.

## Execution modes

Per [execution-modes.md](https://docs.sagewai.ai/docs/architecture/execution-modes):

- `Bare` — Mode 0 — pure orchestration on the worker, no sandbox.
- `Sandboxed` — Mode 1 — untrusted code, no customer creds.
- `Identity` — Mode 2 — sandbox + Sealed identity (DB / API / S3 with customer creds).
- `Full` — Mode 3 — CLI agent (Claude Code, Codex) + artifact destination.
- `FullJit` — Mode 3b — Mode 3 + JIT credential callbacks.

The wrapper exposes all five via the `ExecutionMode` enum.

## Install

```toml
[dependencies]
sagewai = "0.1"
tokio = { version = "1", features = ["full"] }
```

Requires Rust 1.85+ (edition 2024).

## Quick Start (Mode 0 — planning)

```rust
use sagewai::{SagewaiClient, EnqueueRequest, ExecutionMode};

#[tokio::main]
async fn main() -> Result<(), sagewai::Error> {
    let client = SagewaiClient::new("http://localhost:8000", "sk-...")?;

    let resp = client.enqueue_run("summarise-brief", &EnqueueRequest {
        input_data: Some(serde_json::json!({"brief": "Quarterly OKR draft"})),
        execution_mode: ExecutionMode::Bare,
        security_profile_ref: None,
        security_overrides: None,
        artifact_destination: None,
    }).await?;
    println!("enqueued run {} ({})", resp.run_id, resp.status);
    Ok(())
}
```

## Mode 3 example — CLI agent (Claude Code building a portfolio site)

```rust
use sagewai::{ArtifactDestination, EnqueueRequest, ExecutionMode};

let resp = client.enqueue_run("build-portfolio-site", &EnqueueRequest {
    input_data: Some(serde_json::json!({"brief": "minimalist Next.js portfolio"})),
    execution_mode: ExecutionMode::Full,
    security_profile_ref: Some("customer-acme".to_string()),
    security_overrides: None,
    artifact_destination: Some(ArtifactDestination {
        type_: "github".to_string(),
        target: Some("acme/portfolio".to_string()),
        extra: None,
    }),
}).await?;
println!("enqueued Mode 3 run {}", resp.run_id);
```

## Polling for completion

```rust
let run = client.get_workflow_run(&resp.run_id).await?;
println!("status: {} | secret keys (names only): {:?}",
         run.status, run.effective_secret_keys);
```

## Legacy harness API

Chat / agent registry / spend / token methods still exist on the client unchanged. The reference below documents them, but a few signatures and types in the legacy sections may have drifted from the actual `lib.rs` surface and will be reconciled in a follow-up. The Pillar Examples further down reflect the current API.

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
let client = SagewaiClient::new("http://localhost:8000", "sk-...")?;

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
- [REST API reference](https://docs.sagewai.ai/docs/api-reference/rest-api)
- [Sagewai docs](https://docs.sagewai.ai)

## Disclaimer

This software is provided **"AS IS", without warranty of any kind**, express or implied, including but not limited to the warranties of merchantability, fitness for a particular purpose, and noninfringement. In no event shall Sagecurator or any contributor be liable for any claim, damages, or other liability, whether in an action of contract, tort, or otherwise, arising from, out of, or in connection with the software or the use or other dealings in the software. You use it entirely at your own risk. See [LICENSE](LICENSE) (AGPL-3.0, sections 15 and 16) for the full warranty disclaimer and limitation of liability.

## License

AGPL-3.0. See [LICENSE](LICENSE).

Built by [Sagecurator](https://sagewai.ai).
