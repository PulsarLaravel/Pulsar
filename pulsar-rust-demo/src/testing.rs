use laravel::Application;
use laravel::config::filesystems::LocalDisk;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    for_testing(crate::configure())
}

pub fn configure_with(panel: panel::PanelServiceProvider<crate::models::User>) -> ApplicationBuilder {
    for_testing(crate::configure_with(panel))
}

fn for_testing(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_config(|config, _| {
            let scratch = std::env::temp_dir().join(format!("pulsar-rust-demo-tests-{}", std::process::id()));
            config
                .filesystems
                .add_disk("local", LocalDisk::new(scratch.to_string_lossy().into_owned()));
        })
        .refresh_database()
}
