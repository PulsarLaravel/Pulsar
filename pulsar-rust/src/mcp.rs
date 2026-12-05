use laravel::auth::Authenticatable;
use laravel::container::Inject;
use laravel::http::{IntoResponse, Response, StatusCode};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::resource::Registry;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
pub(crate) const INVALID_PARAMS: i64 = -32602;
const LATEST_PROTOCOL: &str = "2025-11-25";
const PROTOCOL_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const SERVER_VERSION: &str = "0.1.0";
const MAX_BODY: usize = 1 << 20;

pub(crate) struct RpcFailure {
    pub code: i64,
    pub message: String,
}

impl RpcFailure {
    pub(crate) fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub(crate) struct ServerName(pub String);

struct Message {
    id: Option<Value>,
    method: String,
    params: Value,
}

fn rpc_error(id: Option<Value>, status: StatusCode, failure: RpcFailure) -> Response {
    (
        status,
        Json(json!({
            "jsonrpc": "2.0",
            "id": id.unwrap_or(Value::Null),
            "error": { "code": failure.code, "message": failure.message },
        })),
    )
        .into_response()
}

fn parse(body: &[u8]) -> Result<Message, (Option<Value>, RpcFailure)> {
    let Ok(raw) = serde_json::from_slice::<Value>(body) else {
        return Err((None, RpcFailure::new(PARSE_ERROR, "Parse error")));
    };
    let Value::Object(fields) = raw else {
        return Err((None, RpcFailure::new(INVALID_REQUEST, "Invalid Request")));
    };
    let id = fields.get("id").cloned();
    let method = fields
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if fields.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || method.is_empty() {
        return Err((id, RpcFailure::new(INVALID_REQUEST, "Invalid Request")));
    }

    Ok(Message {
        id,
        method: method.to_owned(),
        params: fields.get("params").cloned().unwrap_or(Value::Null),
    })
}

pub(crate) async fn method_not_allowed() -> laravel::Result<Response> {
    laravel::abort!(405);
}

pub(crate) async fn endpoint<U: Authenticatable>(
    resources: Inject<Registry<U>>,
    custom: Inject<crate::tool::CustomTools<U>>,
    name: Inject<ServerName>,
    request: Request,
) -> laravel::Result<Response> {
    let user: Option<U> = request.user().await?;
    let body = laravel::axum::body::to_bytes(request.into_http().into_body(), MAX_BODY)
        .await
        .unwrap_or_default();
    let message = match parse(&body) {
        Ok(message) => message,
        Err((id, failure)) => return Ok(rpc_error(id, StatusCode::BAD_REQUEST, failure)),
    };
    let Some(id) = message.id.clone() else {
        return Ok(StatusCode::ACCEPTED.into_response());
    };
    let Some(user) = user else {
        laravel::abort!(401);
    };
    let answer = match message.method.as_str() {
        "initialize" => Ok(initialize(&name.0, &message.params)),
        "ping" => Ok(json!({})),
        "tools/list" => {
            Ok(json!({ "tools": crate::tools::list(&resources, &custom, &user).await? }))
        }
        "tools/call" => crate::tools::call(&resources, &custom, &user, &message.params).await?,
        _ => Err(RpcFailure::new(METHOD_NOT_FOUND, "Method not found")),
    };
    let answer = match answer {
        Ok(result) => result,
        Err(failure) => return Ok(rpc_error(Some(id), StatusCode::OK, failure)),
    };

    Ok(Json(json!({ "jsonrpc": "2.0", "id": id, "result": answer })).into_response())
}

fn initialize(name: &str, params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let version = PROTOCOL_VERSIONS
        .iter()
        .find(|version| **version == requested)
        .copied()
        .unwrap_or(LATEST_PROTOCOL);

    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": name, "version": SERVER_VERSION },
    })
}

pub(crate) fn arguments_of(params: &Value) -> Result<(String, Map<String, Value>), RpcFailure> {
    let Value::Object(params) = params else {
        return Err(RpcFailure::new(INVALID_PARAMS, "Invalid params"));
    };
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(arguments)) => arguments.clone(),
        Some(_) => return Err(RpcFailure::new(INVALID_PARAMS, "Invalid params")),
    };

    Ok((name, arguments))
}
