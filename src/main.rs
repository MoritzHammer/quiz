mod anlass;
mod karten;
mod seiten;
mod sprache;
mod spiel;

use std::net::SocketAddr;

use anyhow::Context;
use axum::{middleware::from_fn, response::Redirect, routing::get, Router};
use bauhaus_kit::{account_routes, app, config::var, delete_account_routes, import_routes, serve, server::init_logging, trash_routes, Kit, KitConfig, Nightly, TrashKind};
use spiel::{archiv, freigabe, gast, host, rueckblick, saetze, Spiele};
use sqlx::migrate::Migrator;

#[derive(rust_embed::RustEmbed)]
#[folder = "web/"]
struct Web;

static MIGRATIONS: Migrator = sqlx::migrate!();

/// Jede Tabelle mit `deleted_at` steht hier, sonst wird Gelöschtes nie aufgeräumt.
static TRASH: &[TrashKind] = &[TrashKind { key: "karte", label: "Karte", table: "cards", title: "title" }];

async fn build(config: KitConfig) -> anyhow::Result<(Kit, Router, Nightly, Spiele)> {
    let kit = Kit::init(config, &MIGRATIONS).await?;
    let spiele = Spiele::load(kit.clone()).await?;
    let (photos, leaving) = (spiele.clone(), spiele.clone());
    let nightly = Nightly::new(kit.clone()).trash(TRASH).job("Alte Profilbilder löschen", move |_| {
        let spiele = photos.clone();
        async move { spiele.sweep().await }
    });
    let api = karten::routes(kit.clone())
        .merge(host::routes(spiele.clone()))
        .merge(rueckblick::routes(spiele.clone()))
        .merge(saetze::routes(spiele.clone()))
        .merge(archiv::routes(spiele.clone()))
        .merge(freigabe::routes(spiele.clone()))
        .merge(import_routes(kit.clone(), karten::Import))
        .merge(trash_routes(kit.clone(), TRASH))
        .merge(nightly.routes())
        .merge(delete_account_routes(kit.clone(), move |_, user| {
            let spiele = leaving.clone();
            async move { spiele.remove_all(user.id).await }
        }))
        .merge(account_routes(kit.clone(), env!("CARGO_PKG_VERSION")));
    // Die Mitspieler liegen neben `/api`: ohne Anmeldung, mit eigenem Schlüssel, siehe `spiel/gast.rs`.
    let router = app::<Web>(&kit, api).layer(from_fn(seiten::versioned)).merge(gast::routes(spiele.clone()));
    Ok((kit, router, nightly, spiele))
}

/// Nur für Mitspieler, ohne Verwaltung. Für den Abend ohne Internet: Der Laptop gibt diesen Anschluss ins WLAN,
/// den mit der Verwaltung behält er für sich.
fn guests_only(kit: &Kit, spiele: &Spiele) -> Router {
    app::<Web>(kit, Router::new()).layer(from_fn(seiten::versioned)).merge(gast::routes(spiele.clone())).route("/", get(|| async { Redirect::temporary("/mit") }))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_logging();
    let (kit, router, nightly, spiele) = build(KitConfig::from_env("quiz")?).await?;
    nightly.spawn();
    spiele.spawn();
    if let Some(addr) = var("GUEST_ADDR") {
        let listener = tokio::net::TcpListener::bind(&addr).await.with_context(|| format!("Adresse {addr} ist nicht frei"))?;
        let service = guests_only(&kit, &spiele).into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, service).with_graceful_shutdown(async move { spiele.stopped().await }).await {
                tracing::error!(%err, "guest listener failed");
            }
        });
    }
    serve(&kit, router).await
}
