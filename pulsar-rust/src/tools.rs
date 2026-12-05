use laravel::auth::Authenticatable;
use serde_json::{Value, json};

use crate::mcp::{INVALID_PARAMS, RpcFailure, arguments_of};
use crate::resource::Registry;

pub(crate) async fn list<U: Authenticatable>(
    _resources: &Registry<U>,
    _user: &U,
) -> laravel::Result<Vec<Value>> {
    Ok(Vec::new())
}

pub(crate) async fn call<U: Authenticatable>(
    _resources: &Registry<U>,
    _user: &U,
    params: &Value,
) -> laravel::Result<Result<Value, RpcFailure>> {
    let (name, _arguments) = match arguments_of(params) {
        Ok(found) => found,
        Err(failure) => return Ok(Err(failure)),
    };

    Ok(Err(RpcFailure::new(
        INVALID_PARAMS,
        format!("Unknown tool \"{name}\"."),
    )))
}

pub(crate) fn result(blocks: Vec<Value>, failed: bool) -> Value {
    let text = Value::Array(blocks.clone()).to_string();

    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": { "blocks": blocks },
        "isError": failed,
    })
}
