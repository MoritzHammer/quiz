//! Rückblick zum Teilen: Rangliste, Preise und die besten Fragen eines beendeten Spiels. Gespeichert, bis der Spielleiter ihn löscht.

use std::collections::HashSet;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
    Json, Router,
};
use bauhaus_kit::{AppError, AppResult, CurrentUser};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::SqlitePool;

use super::{logik::Game, Spiele};

const BEST: usize = 8;

/// Fragen, bei denen die Runde am gespaltensten war, zuerst, Abstimmungen gleich danach. Schätzfragen haben kein Richtig und Falsch und stehen hinten.
pub fn build(g: &Game) -> Value {
    let person = |id: u32| g.player(id).map(|p| json!({ "name": p.name, "avatar": p.avatar, "image": p.image }));
    let mut players: Vec<_> = g.players.iter().map(|p| (g.rank(p), p)).collect();
    players.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
    let players: Vec<Value> = players.iter().map(|(rank, p)| json!({ "rank": rank, "name": p.name, "avatar": p.avatar, "image": p.image, "score": p.score })).collect();
    let prizes: Vec<Value> = g.prizes().into_iter().map(|p| json!({ "title": p.title, "text": p.text, "who": p.who.iter().filter_map(|id| person(*id)).collect::<Vec<_>>() })).collect();
    let mut questions: Vec<_> = g.questions.iter().filter(|q| !q.skipped).collect();
    questions.sort_by_key(|q| if !q.elected.is_empty() { 200 } else if q.asked == 0 { 1000 } else { (i64::from(q.wrong) * 1000 / i64::from(q.asked) - 500).abs() });
    let questions: Vec<Value> = questions
        .into_iter()
        .take(BEST)
        .map(|q| {
            let answer = match &q.number {
                Some(n) => json!({ "number": n.value, "unit": n.unit }),
                None if q.poll => json!({ "text": if q.elected.is_empty() { g.lang.pick("Niemand", "Nobody").into() } else { q.elected.join(g.lang.pick(" und ", " and ")) } }),
                None => json!({ "text": q.solution(g.lang) }),
            };
            json!({ "title": q.title, "image": q.image, "author": q.author_name, "answer": answer, "asked": q.asked, "right": q.asked - q.wrong })
        })
        .collect();
    json!({ "name": g.name, "lang": g.lang, "players": players, "prizes": prizes, "questions": questions })
}

pub async fn save(db: &SqlitePool, token: &str, game: &Game, now: i64) -> anyhow::Result<()> {
    let data = build(game);
    // Beweisfotos, die zu Schlagzeilen und die zu übersprungenen Fragen bleiben in der Runde, der Link geht vielleicht an mehr Leute.
    let private: HashSet<&String> = game.slides().map(|s| s.1).chain(game.players.iter().filter_map(|p| p.headline.as_ref()?.image.as_ref())).chain(game.questions.iter().filter(|q| q.skipped).filter_map(|q| q.image.as_ref())).collect();
    let images: HashSet<&String> = game.images().filter(|i| !private.contains(i)).collect();
    // Gibt es das Konto nicht mehr, wird nichts geschrieben.
    sqlx::query("INSERT OR IGNORE INTO recaps (token, user_id, data, images, players, created_at) SELECT ?1, id, ?2, ?3, ?4, ?5 FROM users WHERE id = ?6")
        .bind(token)
        .bind(data.to_string())
        .bind(serde_json::to_string(&images)?)
        .bind(game.players.len() as i64)
        .bind(now)
        .bind(game.user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn images(db: &SqlitePool) -> anyhow::Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT DISTINCT value FROM recaps, json_each(recaps.images)").fetch_all(db).await?)
}

pub async fn has_image(db: &SqlitePool, id: &str) -> AppResult<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM recaps, json_each(recaps.images) WHERE value = ?)").bind(id).fetch_one(db).await?)
}

/// Für die Seite ohne Anmeldung, siehe `gast.rs`.
pub async fn show(State(spiele): State<Spiele>, Path(token): Path<String>) -> AppResult<Json<Value>> {
    let row: Option<(String, i64)> = sqlx::query_as("SELECT data, created_at FROM recaps WHERE token = ?").bind(token).fetch_optional(&spiele.kit.db).await?;
    let (data, created_at) = row.ok_or(AppError::NotFound)?;
    Ok(Json(json!({ "created_at": created_at, "game": serde_json::from_str::<Value>(&data)? })))
}

pub fn routes(spiele: Spiele) -> Router {
    Router::new().route("/rueckblicke", get(list)).route("/rueckblicke/{token}", delete(remove)).with_state(spiele)
}

#[derive(Serialize, sqlx::FromRow)]
struct Recap {
    token: String,
    /// Fehlt bei Rückblicken von vor Version 0.1.4.
    name: Option<String>,
    players: i64,
    created_at: i64,
}

async fn list(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<Json<Vec<Recap>>> {
    Ok(Json(sqlx::query_as("SELECT token, json_extract(data, '$.name') AS name, players, created_at FROM recaps WHERE user_id = ? ORDER BY created_at DESC").bind(user.id).fetch_all(&spiele.kit.db).await?))
}

async fn remove(State(spiele): State<Spiele>, user: CurrentUser, Path(token): Path<String>) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM recaps WHERE token = ? AND user_id = ?").bind(token).bind(user.id).execute(&spiele.kit.db).await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}
