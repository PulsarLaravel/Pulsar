use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use panel::ai::{Provider, Request, Response, TextSink};
use serde_json::{Value, json};
use spatie_activitylog::Activity;

use app::models::{User, Vehicle};
use app::seeders;

#[derive(Default)]
struct Script {
    turns: Mutex<VecDeque<Value>>,
    requests: Mutex<Vec<Request>>,
}

#[derive(Clone, Default)]
struct Scripted(Arc<Script>);

impl Scripted {
    fn load(&self, turns: &Value) {
        let mut queue = self.0.turns.lock().expect("the script");
        queue.extend(turns.as_array().cloned().unwrap_or_default());
    }

    fn count(&self) -> usize {
        self.0.requests.lock().expect("the requests").len()
    }

    fn request(&self, index: usize) -> Request {
        self.0.requests.lock().expect("the requests")[index].clone()
    }

    fn last(&self) -> Request {
        self.0
            .requests
            .lock()
            .expect("the requests")
            .last()
            .cloned()
            .expect("a request")
    }
}

impl Provider for Scripted {
    fn respond<'a>(&'a self, request: Request, text: TextSink<'a>) -> panel::BoxFuture<'a, laravel::Result<Response>> {
        Box::pin(async move {
            self.0.requests.lock().expect("the requests").push(request);
            let turn = self.0.turns.lock().expect("the script").pop_front();
            let Some(turn) = turn else {
                return Err(laravel::Error::msg("the script ran out"));
            };
            if turn["error"] == true {
                return Err(laravel::Error::msg("scripted failure"));
            }
            for delta in turn["deltas"].as_array().cloned().unwrap_or_default() {
                text(delta.as_str().unwrap_or_default().to_owned()).await;
            }

            Ok(Response {
                content: turn["content"].as_array().cloned().unwrap_or_default(),
                stop_reason: turn["stop_reason"].as_str().unwrap_or_default().to_owned(),
                invalid: turn["invalid"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str().map(str::to_owned))
                    .collect(),
            })
        })
    }
}

fn app_with(provider: &Scripted) -> Application {
    app::testing::configure_with(app::panel().ai(provider.clone())).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn events(body: &str) -> Vec<Value> {
    body.trim()
        .split("\n\n")
        .filter_map(|chunk| {
            let name = chunk.lines().find_map(|line| line.strip_prefix("event: "))?;
            let data = chunk.lines().find_map(|line| line.strip_prefix("data: "))?;
            let data: Value = serde_json::from_str(data).expect("event data is JSON");

            Some(json!([name, data]))
        })
        .collect()
}

fn timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 20
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            10 => *byte == b'T',
            13 | 16 => *byte == b':',
            19 => *byte == b'Z',
            _ => byte.is_ascii_digit(),
        })
}

fn normalized(value: &Value) -> Value {
    match value {
        Value::String(text) if timestamp(text) => json!("1970-01-01T00:00:00Z"),
        Value::Number(number) => json!(number.as_f64()),
        other => other.clone(),
    }
}

fn contains(expected: &Value, actual: &Value) -> bool {
    match expected {
        Value::Object(want) => {
            let Value::Object(got) = actual else {
                return false;
            };
            want.iter()
                .all(|(key, value)| contains(value, got.get(key).unwrap_or(&Value::Null)))
        }
        Value::Array(want) => {
            let Value::Array(got) = actual else {
                return false;
            };
            want.len() == got.len() && want.iter().zip(got).all(|(want, got)| contains(want, got))
        }
        other => normalized(other) == normalized(actual),
    }
}

async fn stored_history() -> laravel::Result<Vec<Value>> {
    let roles: Vec<String> = laravel::db::table("panel_messages")
        .order_by("id")
        .pluck("role")
        .await?;
    let contents: Vec<String> = laravel::db::table("panel_messages")
        .order_by("id")
        .pluck("content")
        .await?;

    Ok(roles
        .into_iter()
        .zip(contents)
        .filter(|(role, _)| role != "display")
        .map(|(role, content)| {
            let mut content: Value = serde_json::from_str(&content).expect("stored content is JSON");
            for block in content.as_array_mut().into_iter().flatten() {
                if block["type"] != "tool_result" {
                    continue;
                }
                let parsed = block["content"]
                    .as_str()
                    .filter(|text| text.starts_with('['))
                    .and_then(|text| serde_json::from_str::<Value>(text).ok());
                if let Some(parsed) = parsed {
                    block["content"] = parsed;
                }
            }

            json!({ "role": role, "content": content })
        })
        .collect())
}

async fn send(app: &Application, user: &User, conversation: &Value, body: &Value) -> TestResponse {
    app.post("/admin/ai/messages")
        .acting_as(user)
        .header("accept", "application/json")
        .json(json!({ "conversation": conversation, "text": body["text"], "context": body["context"] }))
        .await
}

async fn conversation_of(app: &Application, user: &User, resource: &str) -> Value {
    let response = app
        .get(format!("/admin/ai/conversation?resource={resource}"))
        .acting_as(user)
        .await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let answer: Value = response.json();

    answer["conversation"].clone()
}

fn context_at(request: &Request) -> String {
    let last = request.messages.last().expect("a message");
    last["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .rev()
        .find(|text| text.starts_with("<context>"))
        .unwrap_or_default()
        .to_owned()
}

#[laravel::test]
async fn ai_fixtures() -> laravel::Result<()> {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../conformance/fixtures/ai");
    let mut files: Vec<_> = std::fs::read_dir(directory)
        .expect("the fixtures")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        let name = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_owned();
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("a fixture")).expect("JSON");
        let provider = Scripted::default();
        let app = app_with(&provider);
        app.seed(seeders::fleet).await;
        app.scope(async || {
            let user = user(fixture["user"].as_str().unwrap_or_default()).await?;
            let mut conversation = Value::Null;
            for (index, turn) in fixture["turns"].as_array().expect("turns").iter().enumerate() {
                provider.load(&turn["provider"]);
                let first = provider.count();
                let response = match turn["decide"].as_str() {
                    Some(decision) => {
                        app.post(format!("/admin/ai/conversations/{conversation}/confirm"))
                            .acting_as(&user)
                            .header("accept", "application/json")
                            .json(json!({ "decision": decision }))
                            .await
                    }
                    None => send(&app, &user, &conversation, &turn["send"]).await,
                };
                assert_eq!(response.status(), 200, "{name} turn {index}: {}", response.text());
                let got = Value::Array(events(&response.text()));
                for event in got.as_array().into_iter().flatten() {
                    if event[0] == "conversation" {
                        conversation = event[1]["id"].clone();
                    }
                }
                assert!(contains(&turn["events"], &got), "{name} turn {index} events:\n{got:#}");
                if let Some(context) = turn["context"].as_str() {
                    assert_eq!(
                        context_at(&provider.request(first)),
                        context,
                        "{name} turn {index} context"
                    );
                }
            }
            let stored = conversation_of(&app, &user, fixture["resource"].as_str().unwrap_or_default()).await;
            assert!(
                contains(&fixture["transcript"], &stored["transcript"]),
                "{name} transcript:\n{:#}",
                stored["transcript"]
            );
            let history = Value::Array(stored_history().await?);
            assert!(
                contains(&fixture["messages"], &history),
                "{name} stored messages:\n{history:#}"
            );

            Ok::<(), laravel::Error>(())
        })
        .await?;
    }
    Ok(())
}

fn empty_context(resource: &str) -> Value {
    json!({ "resource": resource, "record": null, "search": "", "filters": {} })
}

fn tool_turn(name: &str, input: Value) -> Value {
    json!([{ "deltas": [], "content": [{ "type": "tool_use", "id": "toolu_1", "name": name, "input": input }], "stop_reason": "tool_use" }])
}

fn reply(text: &str) -> Value {
    json!([{ "deltas": [text], "content": [{ "type": "text", "text": text }], "stop_reason": "end_turn" }])
}

fn app_without_ai() -> Application {
    app::testing::configure_with(app::panel()).create()
}

#[laravel::test(app = app_without_ai)]
async fn ai_is_off_without_a_provider(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = app
        .get("/admin")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let payload: Value = serde_json::from_str(&page.text()).expect("a page");

    assert_eq!(payload["props"]["panel"]["ai_url"], Value::Null);
    app.get("/admin/ai/conversation?resource=vehicles")
        .acting_as(&admin)
        .await
        .assert_status(404);
    app.post("/admin/ai/messages")
        .acting_as(&admin)
        .json(json!({ "text": "Hello" }))
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn ai_messages_are_validated() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let admin = user("admin@fleet.test").await?;
        let page = app
            .get("/admin")
            .acting_as(&admin)
            .header("x-inertia", "true")
            .header("x-inertia-version", panel::asset_version())
            .await;
        let payload: Value = serde_json::from_str(&page.text()).expect("a page");
        assert_eq!(payload["props"]["panel"]["ai_url"], "/admin/ai");

        let blank = send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": " ", "context": empty_context("") }),
        )
        .await;
        let long = send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "x".repeat(4001), "context": empty_context("") }),
        )
        .await;
        provider.load(&tool_turn("vehicles_update", json!({ "id": 1, "mileage": 5 })));
        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "Update it", "context": empty_context("") }),
        )
        .await
        .assert_status(200);
        let waiting = send(
            &app,
            &admin,
            &json!(1),
            &json!({ "text": "And another", "context": empty_context("") }),
        )
        .await;
        let nothing = app
            .post("/admin/ai/conversations/1/confirm")
            .acting_as(&admin)
            .json(json!({ "decision": "maybe" }))
            .await;

        assert_eq!(blank.status(), 422);
        assert!(blank.text().contains("The text field is required."), "{}", blank.text());
        assert!(
            long.text()
                .contains("The text field must not be greater than 4000 characters."),
            "{}",
            long.text()
        );
        assert!(
            waiting.text().contains("Confirm or cancel the waiting action first."),
            "{}",
            waiting.text()
        );
        assert!(
            nothing.text().contains("The selected decision is invalid."),
            "{}",
            nothing.text()
        );
        app.post("/admin/ai/conversations/1/confirm")
            .acting_as(&admin)
            .json(json!({ "decision": "cancel" }))
            .await
            .assert_status(200);
        let again = app
            .post("/admin/ai/conversations/1/confirm")
            .acting_as(&admin)
            .json(json!({ "decision": "cancel" }))
            .await;
        assert!(
            again.text().contains("Nothing is waiting for confirmation."),
            "{}",
            again.text()
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn ai_conversations_belong_to_their_admin() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let admin = user("admin@fleet.test").await?;
        let coordinator = user("coordinator@acme.test").await?;
        provider.load(&tool_turn("vehicles_update", json!({ "id": 1, "mileage": 5 })));
        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "Hello", "context": empty_context("vehicles") }),
        )
        .await
        .assert_status(200);

        send(
            &app,
            &coordinator,
            &json!(1),
            &json!({ "text": "Hijack", "context": empty_context("vehicles") }),
        )
        .await
        .assert_status(404);
        app.post("/admin/ai/conversations/1/confirm")
            .acting_as(&coordinator)
            .json(json!({ "decision": "confirm" }))
            .await
            .assert_status(404);

        assert_eq!(conversation_of(&app, &coordinator, "vehicles").await, Value::Null);
        assert_eq!(conversation_of(&app, &admin, "vehicles").await["pending"], true);
        let vehicle = Vehicle::query().filter(Vehicle::id.eq(1_u64)).first_or_fail().await?;
        assert_ne!(vehicle.mileage, 5);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn ai_tools_follow_the_admins_permissions() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let viewer = user("robert@acme.test").await?;
        provider.load(&reply("Hi."));

        send(
            &app,
            &viewer,
            &Value::Null,
            &json!({ "text": "Hello", "context": empty_context("vehicles") }),
        )
        .await
        .assert_status(200);

        let request = provider.last();
        let names: Vec<&str> = request.tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
        assert!(names.contains(&"vehicles_search"), "{names:?}");
        assert!(
            !names.contains(&"vehicles_create") && !names.contains(&"find_available_vehicles"),
            "{names:?}"
        );
        for tool in &request.tools {
            assert!(
                tool["input_schema"].is_object() && tool["description"].is_string(),
                "{tool}"
            );
        }
        assert!(request.system.contains("Fleet Rust"), "{}", request.system);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn ai_writes_are_logged_with_the_conversation() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let admin = user("admin@fleet.test").await?;
        provider.load(&tool_turn("vehicles_update", json!({ "id": 1, "mileage": 9100 })));
        provider.load(&reply("Done."));
        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "Update", "context": { "resource": "vehicles", "record": 1, "search": "", "filters": {} } }),
        )
        .await
        .assert_status(200);

        app.post("/admin/ai/conversations/1/confirm")
            .acting_as(&admin)
            .json(json!({ "decision": "confirm" }))
            .await
            .assert_status(200);

        let logged = Activity::query().order_by(Activity::id).get().await?;
        let last = logged.last().expect("an activity");
        assert_eq!(last.event.as_deref(), Some("updated"));
        assert_eq!(last.properties["source"], "ai");
        assert_eq!(last.properties["tool"], "vehicles_update");
        assert_eq!(last.properties["conversation"], 1);
        let vehicle = Vehicle::query().filter(Vehicle::id.eq(1_u64)).first_or_fail().await?;
        assert_eq!(vehicle.mileage, 9100);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn ai_new_conversations_per_resource() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let admin = user("admin@fleet.test").await?;
        provider.load(&reply("Hi."));
        provider.load(&reply("Hi."));

        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "About vehicles", "context": empty_context("vehicles") }),
        )
        .await
        .assert_status(200);
        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "About drivers", "context": empty_context("drivers") }),
        )
        .await
        .assert_status(200);

        let vehicles = conversation_of(&app, &admin, "vehicles").await;
        let drivers = conversation_of(&app, &admin, "drivers").await;
        assert_eq!(vehicles["title"], "About vehicles");
        assert_eq!(drivers["title"], "About drivers");
        assert_ne!(vehicles["id"], drivers["id"]);
        assert_eq!(conversation_of(&app, &admin, "locations").await, Value::Null);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn ai_conversation_reads_the_first_of_a_repeated_resource() -> laravel::Result<()> {
    let provider = Scripted::default();
    let app = app_with(&provider);
    app.seed(seeders::fleet).await;
    app.scope(async || {
        let admin = user("admin@fleet.test").await?;
        provider.load(&reply("Hi."));
        send(
            &app,
            &admin,
            &Value::Null,
            &json!({ "text": "About vehicles", "context": empty_context("vehicles") }),
        )
        .await
        .assert_status(200);

        let conversation = conversation_of(&app, &admin, "vehicles&resource=locations").await;

        assert_eq!(conversation["title"], "About vehicles");
        Ok(())
    })
    .await
}
