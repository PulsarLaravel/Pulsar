use std::fs;
use std::path::PathBuf;

use laravel::testing::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use laravel::broadcast;

use app::models::User;
use app::seeders;

const REVERB: [(&str, &str); 7] = [
    ("BROADCAST_CONNECTION", "reverb"),
    ("REVERB_APP_ID", "pulsar"),
    ("REVERB_APP_KEY", "pulsar-key"),
    ("REVERB_APP_SECRET", "pulsar-secret"),
    ("REVERB_HOST", "localhost"),
    ("REVERB_PORT", "8080"),
    ("REVERB_SCHEME", "http"),
];

#[derive(Deserialize)]
struct Scenario {
    name: String,
    method: String,
    path: String,
    #[serde(rename = "as")]
    as_user: Option<String>,
    inertia: bool,
    #[serde(default)]
    form: Option<Map<String, Value>>,
    #[serde(default)]
    json: Option<Value>,
    #[serde(default)]
    referer: Option<String>,
    #[serde(default)]
    headers: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    follow: bool,
    #[serde(default)]
    partial: Vec<String>,
    #[serde(default)]
    before: Vec<Step>,
    #[serde(default)]
    bearer: Option<Bearer>,
    languages: Vec<String>,
}

#[derive(Deserialize)]
struct Bearer {
    #[serde(rename = "as")]
    as_user: String,
    team: String,
}

#[derive(Deserialize)]
struct Step {
    #[serde(rename = "as")]
    as_user: String,
    method: String,
    path: String,
    #[serde(default)]
    json: Option<Value>,
}

#[laravel::test]
async fn conformance() -> laravel::Result<()> {
    let directory = capture_directory();

    let mut finished = Vec::new();
    for scenario in scenarios() {
        if !scenario.languages.iter().any(|language| language == "rust") {
            continue;
        }
        let app = app::testing::configure().with_envs(REVERB).create();
        let capture = app
            .scope(async || {
                let _broadcasts = broadcast::fake();
                app.seed(seeders::fleet).await;
                for step in &scenario.before {
                    run_step(&app, &scenario.name, step).await?;
                }
                capture(&app, &scenario).await
            })
            .await?;
        fs::write(directory.join(format!("{}.json", scenario.name)), capture.to_string())
            .expect("the capture is written");
        finished.push(app);
    }

    Ok(())
}

fn scenarios() -> Vec<Scenario> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../conformance/scenarios.json");
    let content = fs::read_to_string(path).expect("the scenarios are readable");

    serde_json::from_str(&content).expect("the scenarios are valid JSON")
}

fn capture_directory() -> PathBuf {
    let root = match std::env::var("PANEL_CAPTURE_DIR") {
        Ok(directory) => PathBuf::from(directory),
        Err(_) => std::env::temp_dir().join(format!("panel-conformance-{}", std::process::id())),
    };
    let directory = root.join("rust");
    fs::create_dir_all(&directory).expect("the capture directory is created");

    directory
}

async fn capture(app: &Application, scenario: &Scenario) -> laravel::Result<Value> {
    let response = send(app, scenario).await?;
    let location = response.header("location").map(path_of);
    let mut page = (None, Value::Null, Value::Null);
    let is_csv = response
        .header("content-type")
        .is_some_and(|content_type| content_type.contains("text/csv"));
    if is_csv && response.status().as_u16() == 200 {
        return Ok(json!({
            "status": 200,
            "location": location,
            "component": Value::Null,
            "props": { "csv": response.text() },
            "live_props": Value::Null,
            "deferred_props": Value::Null,
        }));
    }
    let is_json = response
        .header("content-type")
        .is_some_and(|content_type| content_type.contains("application/json"));
    if let Ok(answer) = serde_json::from_str::<Value>(&response.text())
        && answer.is_object()
        && answer.get("component").is_none()
        && answer["jsonrpc"] != "2.0"
        && is_json
        && response.status().as_u16() == 200
    {
        return Ok(json!({
            "status": 200,
            "location": location,
            "component": Value::Null,
            "props": { "json": normalize_timestamps(answer) },
            "live_props": Value::Null,
            "deferred_props": Value::Null,
        }));
    }
    if let Ok(answer) = serde_json::from_str::<Value>(&response.text())
        && answer["jsonrpc"] == "2.0"
    {
        return Ok(json!({
            "status": response.status().as_u16(),
            "location": location,
            "component": Value::Null,
            "props": { "rpc": normalize_timestamps(answer) },
            "live_props": Value::Null,
            "deferred_props": Value::Null,
        }));
    }

    let is_json = response
        .header("content-type")
        .is_some_and(|content_type| content_type.contains("application/json"));
    let mut deferred = Value::Null;
    if scenario.inertia || is_json {
        page = read_page(&response.text());
        deferred = read_deferred_props(&response.text());
    }
    if let (true, Some(target)) = (scenario.follow, &location) {
        let followed = visit(app, target, &response, scenario.as_user.as_deref()).await;
        page = read_page(&followed.text());
        deferred = read_deferred_props(&followed.text());
    }

    Ok(json!({
        "status": response.status().as_u16(),
        "location": location,
        "component": page.0,
        "props": page.1,
        "live_props": page.2,
        "deferred_props": deferred,
    }))
}

async fn run_step(app: &Application, scenario: &str, step: &Step) -> laravel::Result<()> {
    let user = user(&step.as_user).await?;
    let mut request = match step.method.as_str() {
        "POST" => app.post(&step.path),
        "PUT" => app.put(&step.path),
        "DELETE" => app.delete(&step.path),
        _ => app.get(&step.path),
    };
    request = request.acting_as(&user);
    if let Some(body) = &step.json {
        request = request.json(body);
    }
    let response = request.await;
    assert!(
        response.status().as_u16() < 400,
        "{} {} before {scenario} answered {}: {}",
        step.method,
        step.path,
        response.status(),
        response.text()
    );

    Ok(())
}

async fn send(app: &Application, scenario: &Scenario) -> laravel::Result<laravel::testing::TestResponse> {
    let mut request = match scenario.method.as_str() {
        "POST" => app.post(&scenario.path),
        "PUT" => app.put(&scenario.path),
        "DELETE" => app.delete(&scenario.path),
        _ => app.get(&scenario.path),
    };
    for (name, value) in scenario.headers.iter().flatten() {
        request = request.header(name, value);
    }
    if let Some(email) = &scenario.as_user {
        let user = user(email).await?;
        request = request.acting_as(&user);
    }
    if let Some(bearer) = &scenario.bearer {
        let owner = user(&bearer.as_user).await?;
        let token = panel::issue_token(&owner.id.to_string(), Some(&bearer.team), "Conformance").await?;
        request = request.header("authorization", format!("Bearer {token}"));
    }
    if scenario.inertia {
        request = request
            .header("x-inertia", "true")
            .header("x-inertia-version", panel::asset_version());
    }
    if !scenario.partial.is_empty() {
        request = request
            .header("x-inertia-partial-data", scenario.partial.join(","))
            .header("x-inertia-partial-component", "Panel/ResourceDetail");
    }
    if let Some(referer) = &scenario.referer {
        request = request.from(referer);
    }
    if let Some(body) = &scenario.json {
        request = request.json(body);
    } else if let Some(form) = &scenario.form {
        request = request.form(form);
    }

    Ok(request.await)
}

async fn visit(
    app: &Application,
    path: &str,
    previous: &laravel::testing::TestResponse,
    as_user: Option<&str>,
) -> laravel::testing::TestResponse {
    let mut request = app
        .get(path)
        .with_cookies_from(previous)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version());
    if let Some(email) = as_user {
        let user = user(email).await.expect("the signed-in user exists");
        request = request.acting_as(&user);
    }

    request.await
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn path_of(location: &str) -> String {
    match location.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/".to_owned(), |index| rest[index..].to_owned()),
        None => location.to_owned(),
    }
}

fn normalize_timestamps(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, normalize_timestamps(item)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_timestamps).collect()),
        Value::String(text) if is_contract_timestamp(&text) => json!("1970-01-01T00:00:00Z"),
        Value::String(text) if is_contract_uuid(&text) => json!("00000000-0000-0000-0000-000000000000"),
        other => other,
    }
}

fn is_contract_timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 20
        && text.chars().enumerate().all(|(index, character)| match index {
            4 | 7 => character == '-',
            10 => character == 'T',
            13 | 16 => character == ':',
            19 => character == 'Z',
            _ => character.is_ascii_digit(),
        })
}

fn is_contract_uuid(text: &str) -> bool {
    text.len() == 36
        && text.chars().enumerate().all(|(index, character)| match index {
            8 | 13 | 18 | 23 => character == '-',
            _ => character.is_ascii_hexdigit(),
        })
}

fn read_deferred_props(body: &str) -> Value {
    let Ok(payload) = serde_json::from_str::<Value>(body) else {
        return Value::Null;
    };
    let Some(groups) = payload.get("deferredProps").and_then(Value::as_object) else {
        return Value::Null;
    };
    let sorted: Map<String, Value> = groups
        .iter()
        .map(|(group, props)| {
            let mut names: Vec<String> = props
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            names.sort();
            (group.clone(), json!(names))
        })
        .collect();

    Value::Object(sorted)
}

fn read_page(body: &str) -> (Option<String>, Value, Value) {
    let Ok(payload) = serde_json::from_str::<Value>(body) else {
        return (None, Value::Null, Value::Null);
    };

    let mut props = payload["props"].as_object().cloned().unwrap_or_default();
    if let (None, Some(errors)) = (payload.get("props"), payload.get("errors")) {
        props.insert("errors".to_owned(), errors.clone());
    }
    props.entry("errors").or_insert_with(|| json!({}));
    let flash = payload.get("flash").cloned().unwrap_or_else(|| json!({}));
    props.insert("flash".to_owned(), flash);

    if let (None, Some(message)) = (payload.get("props"), payload.get("message")) {
        props.insert("message".to_owned(), message.clone());
    }

    let component = payload["component"].as_str().map(str::to_owned);

    let live_props = payload.get("liveProps").cloned().unwrap_or(Value::Null);

    (component, normalize_timestamps(Value::Object(props)), live_props)
}
