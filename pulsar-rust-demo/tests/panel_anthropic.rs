use std::collections::HashMap;
use std::sync::Mutex;

use laravel::http::client;
use panel::ai::anthropic::{Config, from_values, provider};
use panel::ai::{Provider, Request};
use serde_json::{Value, json};

const RECORDED: &str = r#"event: message_start
data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-5","content":[],"stop_reason":null,"usage":{"input_tokens":10,"output_tokens":1}}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig-abc"}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Let me "}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"look."}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: content_block_start
data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"vehicles_search","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"filters\": {\"fuel_"}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"type\": \"ev\"}}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":2}

event: content_block_start
data: {"type":"content_block_start","index":3,"content_block":{"type":"tool_use","id":"toolu_2","name":"vehicles_get","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"{\"id\": 4"}}

event: content_block_stop
data: {"type":"content_block_stop","index":3}

event: content_block_start
data: {"type":"content_block_start","index":4,"content_block":{"type":"tool_use","id":"toolu_3","name":"vehicles_get","input":{}}}

event: content_block_stop
data: {"type":"content_block_stop","index":4}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":40}}

event: message_stop
data: {"type":"message_stop"}

"#;

fn request() -> Request {
    Request {
        system: "You are the assistant.".to_owned(),
        tools: vec![json!({
            "name": "vehicles_search",
            "description": "Search vehicles.",
            "input_schema": { "type": "object", "properties": {} },
        })],
        messages: vec![json!({ "role": "user", "content": [{ "type": "text", "text": "Hello" }] })],
    }
}

fn settings() -> Config {
    Config {
        api_key: "sk-test".to_owned(),
        model: "claude-opus-5-5".to_owned(),
        effort: "medium".to_owned(),
        base_url: "https://anthropic.test".to_owned(),
    }
}

#[laravel::test]
async fn the_provider_sends_the_request_and_accumulates_the_stream() -> laravel::Result<()> {
    app::testing::create()
        .scope(async || sends_and_accumulates().await)
        .await
}

async fn sends_and_accumulates() -> laravel::Result<()> {
    let http = client::fake().with(
        "anthropic.test/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(RECORDED),
    );
    let deltas = Mutex::new(Vec::new());
    let sink = |delta: String| -> panel::BoxFuture<'static, ()> {
        deltas.lock().expect("the deltas").push(delta);
        Box::pin(async {})
    };

    let response = provider(settings()).respond(request(), &sink).await?;

    let sent = http.sent();
    let sent = sent.first().expect("a request");
    assert_eq!(sent.url(), "https://anthropic.test/v1/messages");
    assert_eq!(sent.header("x-api-key"), Some("sk-test"));
    assert_eq!(sent.header("anthropic-version"), Some("2026-10-21"));
    assert!(
        sent.header("anthropic-beta")
            .unwrap_or_default()
            .contains("server-side-fallback-2026-07-01")
    );
    let body: Value = sent.json().expect("a JSON body");
    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["max_tokens"], 16000);
    assert_eq!(body["stream"], true);
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["system"], "You are the assistant.");
    assert_eq!(body["output_config"], json!({ "effort": "medium" }));
    assert_eq!(body["cache_control"], json!({ "type": "ephemeral" }));
    assert_eq!(body["tools"][0]["eager_input_streaming"], true);
    assert_eq!(body["tools"][0]["name"], "vehicles_search");
    assert!(body.get("thinking").is_none());
    assert_eq!(*deltas.lock().expect("the deltas"), ["Let me ", "look."]);
    assert_eq!(response.stop_reason, "tool_use");
    assert_eq!(
        response.content,
        vec![
            json!({ "type": "thinking", "thinking": "", "signature": "sig-abc" }),
            json!({ "type": "text", "text": "Let me look." }),
            json!({ "type": "tool_use", "id": "toolu_1", "name": "vehicles_search", "input": { "filters": { "fuel_type": "ev" } } }),
            json!({ "type": "tool_use", "id": "toolu_2", "name": "vehicles_get", "input": {} }),
            json!({ "type": "tool_use", "id": "toolu_3", "name": "vehicles_get", "input": {} }),
        ]
    );
    assert_eq!(response.invalid, ["toolu_2"]);
    Ok(())
}

#[laravel::test]
async fn the_provider_reports_api_errors() -> laravel::Result<()> {
    app::testing::create().scope(async || reports_errors().await).await
}

async fn reports_errors() -> laravel::Result<()> {
    let http = client::fake().with(
        "anthropic.test/*",
        client::response()
            .status(400)
            .json(json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "bad" } })),
    );
    let sink = |_delta: String| -> panel::BoxFuture<'static, ()> { Box::pin(async {}) };

    let failed = provider(settings()).respond(request(), &sink).await;

    assert_eq!(http.sent().len(), 1, "the fake should serve the request");
    let message = failed.err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("bad"), "{message}");
    Ok(())
}

#[test]
fn from_values_needs_a_key_and_allows_turning_it_off() {
    let mut values = HashMap::new();
    assert!(from_values(&values).is_none());
    values.insert("ANTHROPIC_API_KEY", "sk-test".to_owned());
    assert!(from_values(&values).is_some());
    values.insert("ADMIN_AI_PROVIDER", "none".to_owned());
    assert!(from_values(&values).is_none());
}

#[laravel::test]
async fn from_values_uses_the_base_url() -> laravel::Result<()> {
    app::testing::create().scope(async || uses_the_base_url().await).await
}

async fn uses_the_base_url() -> laravel::Result<()> {
    let http = client::fake().with(
        "stub.test/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(RECORDED),
    );
    let values = HashMap::from([
        ("ANTHROPIC_API_KEY", "sk-test".to_owned()),
        ("ANTHROPIC_BASE_URL", "https://stub.test".to_owned()),
    ]);
    let sink = |_delta: String| -> panel::BoxFuture<'static, ()> { Box::pin(async {}) };

    from_values(&values)
        .expect("a provider")
        .respond(request(), &sink)
        .await?;

    let sent = http.sent();
    assert_eq!(sent.first().expect("a request").url(), "https://stub.test/v1/messages");
    Ok(())
}
