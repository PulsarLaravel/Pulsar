use std::collections::HashMap;
use std::sync::Arc;

use laravel::config::Env;
use laravel::http::client;
use laravel::stream::StreamExt;
use serde_json::{Map, Value, json};

use super::{Provider, Request, Response, TextSink};
use crate::resource::BoxFuture;

const DEFAULT_MODEL: &str = "claude-opus-5-5";
const DEFAULT_EFFORT: &str = "medium";
const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const MAX_TOKENS: u32 = 16000;
const SETTINGS: [&str; 5] = [
    "ADMIN_AI_PROVIDER",
    "ANTHROPIC_API_KEY",
    "ADMIN_AI_MODEL",
    "ADMIN_AI_EFFORT",
    "ANTHROPIC_BASE_URL",
];

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub api_key: String,
    pub model: String,
    pub effort: String,
    pub base_url: String,
}

#[derive(Clone, Debug)]
pub struct Anthropic {
    settings: Config,
}

pub fn provider(settings: Config) -> Anthropic {
    let or = |value: &str, fallback: &str| match value.is_empty() {
        true => fallback.to_owned(),
        false => value.to_owned(),
    };

    Anthropic {
        settings: Config {
            api_key: settings.api_key.clone(),
            model: or(&settings.model, DEFAULT_MODEL),
            effort: or(&settings.effort, DEFAULT_EFFORT),
            base_url: or(&settings.base_url, DEFAULT_BASE_URL),
        },
    }
}

pub fn from_values(values: &HashMap<&str, String>) -> Option<Anthropic> {
    let value = |name: &str| values.get(name).cloned().unwrap_or_default();
    if value("ADMIN_AI_PROVIDER").eq_ignore_ascii_case("none")
        || value("ANTHROPIC_API_KEY").is_empty()
    {
        return None;
    }

    Some(provider(Config {
        api_key: value("ANTHROPIC_API_KEY"),
        model: value("ADMIN_AI_MODEL"),
        effort: value("ADMIN_AI_EFFORT"),
        base_url: value("ANTHROPIC_BASE_URL"),
    }))
}

pub fn from_env(env: &Env) -> Option<Arc<dyn Provider>> {
    let values: HashMap<&str, String> = SETTINGS
        .iter()
        .filter_map(|name| env.get::<String>(name).map(|value| (*name, value)))
        .collect();

    from_values(&values).map(|found| Arc::new(found) as Arc<dyn Provider>)
}

impl Anthropic {
    fn body(&self, request: &Request) -> Value {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                let mut streamed = tool.as_object().cloned().unwrap_or_default();
                streamed.insert("eager_input_streaming".to_owned(), json!(true));
                Value::Object(streamed)
            })
            .collect();

        json!({
            "model": self.settings.model,
            "max_tokens": MAX_TOKENS,
            "stream": true,
            "system": request.system,
            "tools": tools,
            "messages": request.messages,
            "output_config": { "effort": self.settings.effort },
            "fallbacks": "default",
            "cache_control": { "type": "ephemeral" },
        })
    }
}

impl Provider for Anthropic {
    fn respond<'a>(
        &'a self,
        request: Request,
        text: TextSink<'a>,
    ) -> BoxFuture<'a, laravel::Result<Response>> {
        Box::pin(async move {
            let response = client::post(format!("{}/v1/messages", self.settings.base_url))
                .header("x-api-key", &self.settings.api_key)
                .header("anthropic-version", API_VERSION)
                .header("anthropic-beta", FALLBACK_BETA)
                .accept("text/event-stream")
                .json(self.body(&request))
                .stream()
                .await?;
            if !response.successful() {
                let status = response.status();
                let failed = response.into_response().await?;
                return Err(laravel::Error::msg(format!(
                    "anthropic: the API answered {status}: {}",
                    failed.text()
                )));
            }
            let mut built = Accumulator::default();
            let mut events = response.events();
            while let Some(event) = events.next().await {
                let event = event?;
                let Ok(data) = serde_json::from_str::<Value>(event.data()) else {
                    continue;
                };
                if let Some(delta) = built.add(&data)? {
                    text(delta).await;
                }
            }

            built.response()
        })
    }
}

#[derive(Default)]
struct Accumulator {
    blocks: Vec<Value>,
    partial: HashMap<usize, String>,
    invalid: Vec<String>,
    stop: String,
}

impl Accumulator {
    fn add(&mut self, event: &Value) -> laravel::Result<Option<String>> {
        let index = event["index"].as_u64().unwrap_or_default() as usize;
        match event["type"].as_str().unwrap_or_default() {
            "error" => Err(laravel::Error::msg(format!(
                "anthropic: {}",
                event["error"]["message"]
                    .as_str()
                    .unwrap_or("the stream failed")
            ))),
            "content_block_start" => {
                while self.blocks.len() <= index {
                    self.blocks.push(Value::Null);
                }
                self.blocks[index] = event["content_block"].clone();
                Ok(None)
            }
            "content_block_delta" => self.delta(index, &event["delta"]),
            "content_block_stop" => {
                self.finish(index);
                Ok(None)
            }
            "message_delta" => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop = reason.to_owned();
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn delta(&mut self, index: usize, delta: &Value) -> laravel::Result<Option<String>> {
        let Some(block) = self.blocks.get_mut(index).filter(|block| block.is_object()) else {
            return Err(laravel::Error::msg(format!(
                "anthropic: a delta for unknown block {index}"
            )));
        };
        let piece = |key: &str| delta[key].as_str().unwrap_or_default().to_owned();
        match delta["type"].as_str().unwrap_or_default() {
            "text_delta" => {
                let added = piece("text");
                let joined = format!("{}{added}", block["text"].as_str().unwrap_or_default());
                block["text"] = json!(joined);
                return Ok(Some(added));
            }
            "thinking_delta" => {
                let joined = format!(
                    "{}{}",
                    block["thinking"].as_str().unwrap_or_default(),
                    piece("thinking")
                );
                block["thinking"] = json!(joined);
            }
            "signature_delta" => block["signature"] = delta["signature"].clone(),
            "input_json_delta" => self
                .partial
                .entry(index)
                .or_default()
                .push_str(&piece("partial_json")),
            "citations_delta" => {
                let mut citations = block["citations"].as_array().cloned().unwrap_or_default();
                citations.push(delta["citation"].clone());
                block["citations"] = Value::Array(citations);
            }
            _ => {}
        }

        Ok(None)
    }

    fn finish(&mut self, index: usize) {
        let Some(partial) = self
            .partial
            .get(&index)
            .filter(|partial| !partial.trim().is_empty())
        else {
            return;
        };
        let parsed = serde_json::from_str::<Map<String, Value>>(partial);
        let Some(block) = self.blocks.get_mut(index) else {
            return;
        };
        match parsed {
            Ok(input) => block["input"] = Value::Object(input),
            Err(_) => {
                block["input"] = json!({});
                if let Some(id) = block["id"].as_str() {
                    self.invalid.push(id.to_owned());
                }
            }
        }
    }

    fn response(self) -> laravel::Result<Response> {
        if self.stop.is_empty() {
            return Err(laravel::Error::msg(
                "anthropic: the stream ended without a stop reason",
            ));
        }

        Ok(Response {
            content: self.blocks.into_iter().filter(Value::is_object).collect(),
            stop_reason: self.stop,
            invalid: self.invalid,
        })
    }
}
