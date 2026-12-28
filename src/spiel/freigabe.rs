//! Geheimer Link zu den Kategorien: Wer ihn hat, sieht, ergänzt und ändert sie ohne Anmeldung. Löschen, die übrigen Karten
//! und das Spiel bleiben der Spielleitung. Sie schaltet den Link ein und aus.

use std::time::Duration;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
    Json, Router,
};
use bauhaus_kit::{begin_write, limit::Limit, AppError, AppResult, CurrentUser};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;

use super::{host::base_url, new_token, Spiele};
use crate::karten::{self, CardInput};

/// So viele Kategorien darf es geben, bevor über den Link keine mehr dazukommt.
const MAX: i64 = 60;
/// Für alle Links zusammen, nicht je Adresse: Er könnte weitergegeben worden sein.
const CHANGES: Limit = Limit { name: "freigabe", max: 200, window: Duration::from_secs(600) };

/// Für die Spielleitung, hinter der Anmeldung.
pub fn routes(spiele: Spiele) -> Router {
    Router::new().route("/kategorien-link", get(current).post(enable).delete(disable)).with_state(spiele)
}

/// Ohne Anmeldung, hängt in `gast.rs` unter `/mit/api`.
pub fn guest_routes() -> Router<Spiele> {
    Router::new().route("/mit/api/kategorien/{token}", get(list).post(create)).route("/mit/api/kategorien/{token}/{id}", put(update))
}

fn link(spiele: &Spiele, headers: &HeaderMap, token: Option<String>) -> Json<Value> {
    Json(json!({ "url": token.map(|t| format!("{}/mit/kategorien.html#{t}", base_url(&spiele.kit.config, headers))) }))
}

async fn current(State(spiele): State<Spiele>, user: CurrentUser, headers: HeaderMap) -> AppResult<Json<Value>> {
    let token = sqlx::query_scalar("SELECT token FROM card_links WHERE user_id = ?").bind(user.id).fetch_optional(&spiele.kit.db).await?;
    Ok(link(&spiele, &headers, token))
}

/// Ist der Link schon an, bleibt es derselbe.
async fn enable(State(spiele): State<Spiele>, user: CurrentUser, headers: HeaderMap) -> AppResult<Json<Value>> {
    sqlx::query("INSERT INTO card_links (user_id, token) VALUES (?, ?) ON CONFLICT (user_id) DO NOTHING").bind(user.id).bind(new_token()?).execute(&spiele.kit.db).await?;
    current(State(spiele), user, headers).await
}

async fn disable(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM card_links WHERE user_id = ?").bind(user.id).execute(&spiele.kit.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn owner(db: &SqlitePool, token: &str) -> AppResult<i64> {
    sqlx::query_scalar("SELECT user_id FROM card_links WHERE token = ?").bind(token).fetch_optional(db).await?.ok_or(AppError::NotFound)
}

#[derive(Serialize, sqlx::FromRow)]
struct Item {
    id: i64,
    title: String,
    hint: String,
}

#[derive(Deserialize)]
struct Input {
    title: String,
    #[serde(default)]
    hint: String,
}

async fn list(State(spiele): State<Spiele>, Path(token): Path<String>) -> AppResult<Json<Vec<Item>>> {
    let user_id = owner(&spiele.kit.db, &token).await?;
    let items = sqlx::query_as("SELECT id, title, hint FROM cards WHERE user_id = ? AND kind = 'kategorie' AND deleted_at IS NULL ORDER BY chosen DESC, id").bind(user_id);
    Ok(Json(items.fetch_all(&spiele.kit.db).await?))
}

async fn create(State(spiele): State<Spiele>, Path(token): Path<String>, Json(input): Json<Input>) -> AppResult<StatusCode> {
    let user_id = owner(&spiele.kit.db, &token).await?;
    spiele.kit.limiter.hit(CHANGES, None)?;
    let card = CardInput::category(input.title, input.hint)?;
    let mut tx = begin_write(&spiele.kit.db).await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cards WHERE user_id = ? AND kind = 'kategorie' AND deleted_at IS NULL").bind(user_id).fetch_one(&mut *tx).await?;
    if count >= MAX {
        return Err(AppError::Conflict(format!("Es gibt schon {MAX} Kategorien, mehr gehen nicht.")));
    }
    karten::insert(&mut tx, user_id, &card).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update(State(spiele): State<Spiele>, Path((token, id)): Path<(String, i64)>, Json(input): Json<Input>) -> AppResult<StatusCode> {
    let user_id = owner(&spiele.kit.db, &token).await?;
    spiele.kit.limiter.hit(CHANGES, None)?;
    let card = CardInput::category(input.title, input.hint)?;
    let done = sqlx::query("UPDATE cards SET title = ?, hint = ? WHERE id = ? AND user_id = ? AND kind = 'kategorie' AND deleted_at IS NULL")
        .bind(card.title).bind(card.hint).bind(id).bind(user_id)
        .execute(&spiele.kit.db)
        .await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::{header, Request}};
    use bauhaus_kit::testing::{call, config, send};
    use serde_json::{json, Value};

    /// Ohne Anmeldung, wie über den Link.
    async fn guest(app: &axum::Router, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let body = body.map_or(Body::empty(), |b| Body::from(b.to_string()));
        let req = Request::builder().method(method).uri(path).header(header::CONTENT_TYPE, "application/json").body(body).unwrap();
        let (status, body) = send(app, req, "203.0.113.9").await;
        (status, body)
    }

    #[tokio::test]
    async fn link_oeffnet_nur_die_kategorien_und_laesst_sich_abschalten() {
        let (_, app, ..) = crate::build(config("freigabe")).await.unwrap();
        for name in ["alice", "bob"] { call(&app, name, "GET", "/api/karten", None).await; }
        assert_eq!(call(&app, "alice", "GET", "/api/kategorien-link", None).await.1["url"], Value::Null, "erst einmal aus");
        let url = call(&app, "alice", "POST", "/api/kategorien-link", None).await.1["url"].as_str().unwrap().to_string();
        assert_eq!(call(&app, "alice", "POST", "/api/kategorien-link", None).await.1["url"], json!(url));
        assert_eq!(call(&app, "bob", "GET", "/api/kategorien-link", None).await.1["url"], Value::Null);
        let path = format!("/mit/api/kategorien/{}", url.split_once('#').unwrap().1);

        let (status, items) = guest(&app, "GET", &path, None).await;
        assert_eq!((status, items.as_array().unwrap().len()), (200, 21));
        let first = &items[0]["id"];
        assert_eq!(guest(&app, "POST", &path, Some(json!({ "title": "Aus dem Link", "kind": "wahrheit" }))).await.0, 204);
        assert_eq!(guest(&app, "POST", &path, Some(json!({ "title": " " }))).await.0, 400);
        assert_eq!(guest(&app, "PUT", &format!("{path}/{first}"), Some(json!({ "title": "Umbenannt" }))).await.0, 204);
        assert_eq!(guest(&app, "DELETE", &format!("{path}/{first}"), None).await.0, 405, "löschen geht nicht");

        // Weder andere Karten noch die von Bob, und nichts von der Verwaltung.
        let find = |cards: &Value, kind: &str| cards.as_array().unwrap().iter().find(|c| c["kind"] == kind).unwrap()["id"].clone();
        let (alice, bob) = (call(&app, "alice", "GET", "/api/karten", None).await.1, call(&app, "bob", "GET", "/api/karten", None).await.1);
        for id in [find(&alice, "wahrheit"), find(&bob, "kategorie")] {
            assert_eq!(guest(&app, "PUT", &format!("{path}/{id}"), Some(json!({ "title": "x" }))).await.0, 404);
        }
        assert!(alice.as_array().unwrap().iter().any(|c| c["title"] == "Aus dem Link" && c["kind"] == "kategorie" && c["chosen"] == true));
        assert!(alice.as_array().unwrap().iter().any(|c| c["title"] == "Umbenannt"));

        call(&app, "bob", "DELETE", "/api/kategorien-link", None).await;
        assert_eq!(guest(&app, "GET", &path, None).await.0, 200, "Bob schaltet nur seinen ab");
        assert_eq!(call(&app, "alice", "DELETE", "/api/kategorien-link", None).await.0, 204);
        assert_eq!(guest(&app, "GET", &path, None).await.0, 404);
        assert_eq!(guest(&app, "POST", &path, Some(json!({ "title": "zu spät" }))).await.0, 404);
        assert_ne!(call(&app, "alice", "POST", "/api/kategorien-link", None).await.1["url"], json!(url), "eingeschaltet gibt es einen neuen");
    }
}
