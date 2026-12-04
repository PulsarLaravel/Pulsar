use std::sync::{Arc, LazyLock};

use laravel::auth::Authenticatable;
use laravel::inertia::{self, Props, RootPage};
use laravel::prelude::Request;
use laravel::view::Html;
use sha2::{Digest, Sha256};

use crate::share::Shared;

const APP_JS: &[u8] = include_bytes!("../dist/app.js");
const STYLE_CSS: &[u8] = include_bytes!("../dist/style.css");

static ASSET_VERSION: LazyLock<String> = LazyLock::new(|| {
    let digest = Sha256::new()
        .chain_update(b"app.js")
        .chain_update(APP_JS)
        .chain_update(b"style.css")
        .chain_update(STYLE_CSS)
        .finalize();

    digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
});

pub fn asset_version() -> String {
    ASSET_VERSION.clone()
}

pub struct PanelInertia<U> {
    shared: Arc<Shared<U>>,
}

impl<U> PanelInertia<U> {
    pub fn new(shared: Arc<Shared<U>>) -> Self {
        Self { shared }
    }
}

impl<U: Authenticatable> inertia::Middleware for PanelInertia<U> {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("panel::app").render()
    }

    fn version(&self) -> Option<String> {
        Some(asset_version())
    }

    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        self.shared.props(request).await
    }
}
