//! Sicherungen ganzer Quizze. Von selbst alle paar Minuten, vor dem Start, vor dem Entfernen eines Mitspielers und beim Beenden.
//! Jede lässt sich mit Spielstand, Mitspielern, Fragen und Fotos zurückholen.

use std::collections::HashSet;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use bauhaus_kit::{AppError, AppResult, CurrentUser};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::SqlitePool;

use super::{logik::{Game, Phase}, now, platz::Own, Spiele};

/// Abstand der automatischen Sicherungen, solange sich etwas ändert.
pub const EVERY_MS: i64 = 10 * 60 * 1000;
/// So viele automatische bleiben je Quiz, das reicht für einen langen Abend. Dazu eine je Tag.
const KEEP: i64 = 30;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const KEEP_DAYS: i64 = 30;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Auto,
    Hand,
    Beendet,
}

/// Ein Stand, der noch in die Datenbank muss.
pub struct Snap {
    pub game: Game,
    pub kind: Kind,
    pub note: String,
}

impl Snap {
    pub fn auto(game: &Game, note: impl Into<String>) -> Self {
        Self { game: game.clone(), kind: Kind::Auto, note: note.into() }
    }
}

/// Ohne Mitspieler gibt es nichts zu sichern.
pub async fn save(db: &SqlitePool, snap: &Snap, now: i64) -> anyhow::Result<()> {
    let Snap { game, kind, note } = snap;
    if game.players.is_empty() {
        return Ok(());
    }
    let kind = match kind { Kind::Auto => "auto", Kind::Hand => "hand", Kind::Beendet => "beendet" };
    let images: HashSet<&String> = game.images().collect();
    // Gibt es das Konto nicht mehr, wird nichts geschrieben.
    sqlx::query(
        "INSERT INTO archive (user_id, code, kind, note, name, phase, players, questions, state, images, created_at)
         SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11 FROM users WHERE id = ?1",
    )
    .bind(game.user_id)
    .bind(&game.code)
    .bind(kind)
    .bind(note)
    .bind(&game.name)
    .bind(serde_json::to_value(game.phase)?.as_str())
    .bind(game.players.len() as i64)
    .bind(game.question_count() as i64)
    .bind(serde_json::to_string(game)?)
    .bind(serde_json::to_string(&images)?)
    .bind(now)
    .execute(db)
    .await?;
    sqlx::query(
        "DELETE FROM archive WHERE kind = 'auto' AND user_id = ?1 AND code = ?2
           AND id NOT IN (SELECT id FROM archive WHERE kind = 'auto' AND user_id = ?1 AND code = ?2 ORDER BY id DESC LIMIT ?3)
           AND id NOT IN (SELECT MAX(id) FROM archive WHERE kind = 'auto' AND user_id = ?1 AND code = ?2 GROUP BY created_at / ?4)",
    )
    .bind(game.user_id)
    .bind(&game.code)
    .bind(KEEP)
    .bind(DAY_MS)
    .execute(db)
    .await?;
    Ok(())
}

/// Nächtliche Aufgabe: Automatische Sicherungen verschwinden nach einem Monat, alles andere bleibt.
pub async fn sweep(db: &SqlitePool, now: i64) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM archive WHERE kind = 'auto' AND created_at < ?").bind(now - KEEP_DAYS * DAY_MS).execute(db).await?;
    Ok(())
}

pub async fn images(db: &SqlitePool) -> anyhow::Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT DISTINCT value FROM archive, json_each(archive.images)").fetch_all(db).await?)
}

pub fn routes(spiele: Spiele) -> Router {
    Router::new()
        .route("/archiv", get(list).post(keep))
        .route("/archiv/{id}", delete(remove))
        .route("/archiv/{id}/zurueck", post(bring_back))
        .with_state(spiele)
}

#[derive(Serialize, sqlx::FromRow)]
struct Row {
    id: i64,
    code: String,
    kind: String,
    note: String,
    name: String,
    phase: String,
    players: i64,
    questions: i64,
    created_at: i64,
}

async fn list(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<Json<Vec<Row>>> {
    let sql = "SELECT id, code, kind, note, name, phase, players, questions, created_at FROM archive WHERE user_id = ? ORDER BY id DESC";
    Ok(Json(sqlx::query_as(sql).bind(user.id).fetch_all(&spiele.kit.db).await?))
}

/// Sichert das laufende Quiz, bis man es löscht.
async fn keep(State(spiele): State<Spiele>, Own(code): Own) -> AppResult<StatusCode> {
    let game = spiele.game(&code).ok_or(AppError::NotFound)?;
    if game.players.is_empty() {
        return Err(AppError::Conflict("Noch ist niemand dabei, es gibt nichts zu sichern.".into()));
    }
    save(&spiele.kit.db, &Snap { game, kind: Kind::Hand, note: "Von Hand gesichert".into() }, now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(spiele): State<Spiele>, user: CurrentUser, Path(id): Path<i64>) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM archive WHERE id = ? AND user_id = ?").bind(id).bind(user.id).execute(&spiele.kit.db).await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

/// Holt einen Stand zurück. Läuft dieses Quiz noch, wird es vorher selbst gesichert, also geht auch das Zurückholen zurück. Andere bleiben offen.
async fn bring_back(State(spiele): State<Spiele>, user: CurrentUser, Path(id): Path<i64>) -> AppResult<Json<Value>> {
    let row: Option<(String, i64)> = sqlx::query_as("SELECT state, created_at FROM archive WHERE id = ? AND user_id = ?").bind(id).bind(user.id).fetch_optional(&spiele.kit.db).await?;
    let (state, at) = row.ok_or(AppError::NotFound)?;
    let mut game: Game = serde_json::from_str(&state).map_err(|err| {
        tracing::error!(%err, id, "archived game is not readable");
        AppError::Conflict("Diese Version kann die Sicherung nicht lesen. Sie bleibt gespeichert.".into())
    })?;
    game.relax(crate::karten::relaxed());
    if let Some(running) = spiele.game(&game.code).filter(|g| g.user_id == user.id) {
        save(&spiele.kit.db, &Snap::auto(&running, "Vor dem Zurückholen"), now()).await?;
    }
    let code = spiele.replace(user.id, game, at)?;
    spiele.refresh_headlines(&code).await?;
    Ok(Json(json!({ "code": code })))
}

pub fn ended(game: Game) -> Snap {
    let note = if game.phase == Phase::Ende { "Zu Ende gespielt" } else { "Beendet" };
    Snap { game, kind: Kind::Beendet, note: note.into() }
}
