//! Gespeicherte Fragen des Nutzers: ansehen, aus einem Quiz speichern, in ein Quiz übernehmen, löschen.

use std::collections::HashSet;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use bauhaus_kit::{AppError, AppResult, CurrentUser};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use super::{logik::QuestionSet, now, platz::Own, Spiele};

pub fn routes(spiele: Spiele) -> Router {
    Router::new()
        .route("/saetze", get(list))
        .route("/saetze/{id}", delete(remove))
        .route("/spiel/saetze", post(save))
        .route("/spiel/vorrat", post(add))
        .route("/spiel/vorrat/{id}", delete(take_out))
        .with_state(spiele)
}

pub async fn images(db: &SqlitePool) -> anyhow::Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT DISTINCT value FROM question_sets, json_each(question_sets.images)").fetch_all(db).await?)
}

#[derive(Serialize, sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    questions: i64,
    created_at: i64,
}

async fn list(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<Json<Vec<Row>>> {
    let sql = "SELECT id, json_extract(data, '$.name') AS name, json_array_length(data, '$.questions') AS questions, created_at FROM question_sets WHERE user_id = ? ORDER BY created_at DESC, id DESC";
    Ok(Json(sqlx::query_as(sql).bind(user.id).fetch_all(&spiele.kit.db).await?))
}

async fn save(State(spiele): State<Spiele>, user: CurrentUser, Own(code): Own) -> AppResult<StatusCode> {
    let set = spiele.read(&code, |g| Some(g.as_set())).ok_or(AppError::NotFound)??;
    let images: HashSet<&String> = set.images().collect();
    sqlx::query("INSERT INTO question_sets (user_id, data, images, created_at) VALUES (?, ?, ?, ?)")
        .bind(user.id).bind(serde_json::to_string(&set)?).bind(serde_json::to_string(&images)?).bind(now())
        .execute(&spiele.kit.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(spiele): State<Spiele>, user: CurrentUser, Path(id): Path<i64>) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM question_sets WHERE id = ? AND user_id = ?").bind(id).bind(user.id).execute(&spiele.kit.db).await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

#[derive(Deserialize)]
struct Add {
    id: i64,
}

async fn add(State(spiele): State<Spiele>, user: CurrentUser, Own(code): Own, Json(input): Json<Add>) -> AppResult<StatusCode> {
    let data: Option<String> = sqlx::query_scalar("SELECT data FROM question_sets WHERE id = ? AND user_id = ?").bind(input.id).bind(user.id).fetch_optional(&spiele.kit.db).await?;
    let mut set: QuestionSet = serde_json::from_str(&data.ok_or(AppError::NotFound)?)?;
    set.id = input.id;
    spiele.change(&code, |g| g.add_set(set))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn take_out(State(spiele): State<Spiele>, Own(code): Own, Path(id): Path<i64>) -> AppResult<StatusCode> {
    spiele.change(&code, |g| g.drop_set(id))?;
    Ok(StatusCode::NO_CONTENT)
}
