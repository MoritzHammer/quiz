//! Karten: Kategorien und Strafen, die der Spielleiter vorbereitet. Jeder Nutzer hat seine eigenen.

use std::{collections::{HashMap, HashSet}, sync::LazyLock};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use bauhaus_kit::{begin_write, csv_download, json_download, AppError, AppResult, CurrentUser, ImportFile, Importer, Kit};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::{spiel::logik::{Category, Penalty}, sprache::Lang};

const KINDS: [&str; 5] = ["kategorie", "wahrheit", "pflicht", "ersatz", "schlagzeile"];
/// Was ein neuer Nutzer vorfindet.
const START: &str = include_str!("texte/karten.json");
/// Der Vorrat für ein Quiz auf Englisch.
const START_EN: &str = include_str!("texte/cards.json");

pub fn routes(kit: Kit) -> Router {
    Router::new()
        .route("/karten", get(list).post(create))
        .route("/karten/{id}", put(update).delete(remove))
        .route("/karten/{id}/restore", post(restore))
        .route("/export.csv", get(export_csv))
        .route("/export.json", get(export_json))
        .with_state(kit)
}

#[derive(Serialize, sqlx::FromRow)]
struct Card {
    id: i64,
    kind: String,
    title: String,
    hint: String,
    /// Nur bei Kategorien: Die Frage steht schon fest, man schreibt nur Antworten. `{Name}` wird zum Namen des Autors.
    question: String,
    /// Nur bei Kategorien: beim nächsten Spiel dabei.
    chosen: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
pub struct CardInput {
    kind: String,
    pub title: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    question: String,
    #[serde(default = "yes")]
    chosen: bool,
}

impl CardInput {
    pub fn category(title: String, hint: String) -> AppResult<Self> {
        Self { kind: "kategorie".into(), title, hint, question: String::new(), chosen: true }.check()
    }

    fn check(self) -> AppResult<Self> {
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let kind = self.kind.trim().to_lowercase();
        let max = if kind == "kategorie" { 40 } else { 160 };
        let title = clean(&self.title);
        if !KINDS.contains(&kind.as_str()) {
            return Err(AppError::bad("Die Art ist Kategorie, Wahrheit, Pflicht, Ersatz oder Schlagzeile."));
        }
        if title.is_empty() || title.chars().count() > max {
            return Err(AppError::bad(format!("Der Text braucht 1 bis {max} Zeichen.")));
        }
        let hint = if kind == "kategorie" { clean(&self.hint) } else { String::new() };
        if hint.chars().count() > 160 {
            return Err(AppError::bad("Der Hinweis hat höchstens 160 Zeichen."));
        }
        let question = if kind == "kategorie" { clean(&self.question) } else { String::new() };
        // Mit dem Namen passt sie noch in die 160 Zeichen einer Frage.
        if question.chars().count() > 120 || question.matches("{Name}").count() > 2 {
            return Err(AppError::bad("Die feste Frage hat höchstens 120 Zeichen und zweimal {Name}."));
        }
        Ok(Self { kind, title, hint, question, chosen: self.chosen })
    }
}

pub async fn insert(db: &mut SqliteConnection, user_id: i64, c: &CardInput) -> AppResult<()> {
    sqlx::query("INSERT INTO cards (user_id, kind, title, hint, question, chosen) VALUES (?, ?, ?, ?, ?, ?)").bind(user_id).bind(&c.kind).bind(&c.title).bind(&c.hint).bind(&c.question).bind(c.chosen).execute(db).await?;
    Ok(())
}

/// Alle Karten. Wer noch nie welche hatte, auch keine gelöschten, bekommt den Startsatz.
async fn all(kit: &Kit, user: &CurrentUser) -> AppResult<Vec<Card>> {
    let known: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM cards WHERE user_id = ?)").bind(user.id).fetch_one(&kit.db).await?;
    if !known {
        let mut tx = begin_write(&kit.db).await?;
        // Noch einmal in der Transaktion: Zwei Anfragen zugleich legen den Satz sonst doppelt an.
        if !sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM cards WHERE user_id = ?)").bind(user.id).fetch_one(&mut *tx).await? {
            for card in serde_json::from_str::<Vec<CardInput>>(START)? {
                insert(&mut tx, user.id, &card.check()?).await?;
            }
        }
        tx.commit().await?;
    }
    Ok(sqlx::query_as("SELECT id, kind, title, hint, question, chosen FROM cards WHERE user_id = ? AND deleted_at IS NULL ORDER BY id").bind(user.id).fetch_all(&kit.db).await?)
}

/// Die kleinen Aufgaben vor 0.2.3 waren viel anstrengender als ein Schluck. Alter Text und was seitdem dort steht, selbst geschriebene fehlen hier.
pub fn relaxed() -> &'static HashMap<String, String> {
    static MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| serde_json::from_str(include_str!("texte/entspannt.json")).unwrap_or_default());
    &MAP
}

/// Tauscht die alten Aufgaben auch in schon angelegten Karten. Ohne Migration, damit der Weg zurück zur vorigen Version offen bleibt.
pub async fn relax(db: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query("UPDATE cards SET title = (SELECT value FROM json_each(?1) WHERE key = cards.title) WHERE kind = 'ersatz' AND title IN (SELECT key FROM json_each(?1))")
        .bind(serde_json::to_string(relaxed())?)
        .execute(db)
        .await?;
    Ok(())
}

/// Kategorien, welche davon ausgewählt sind, und der Vorrat an Strafen für ein neues Spiel. Ohne eigene kleine Aufgaben gelten die aus dem Startsatz.
///
/// Auf Englisch gilt der englische Startsatz. Dazu kommen Kategorien, die der Spielleiter selbst angelegt hat, aber nicht ausgewählt.
pub async fn for_game(kit: &Kit, user: &CurrentUser, lang: Lang) -> AppResult<(Vec<Category>, Vec<String>, Vec<(Penalty, String)>)> {
    let (mut categories, mut chosen, mut dares) = (Vec::new(), Vec::new(), Vec::new());
    let mut cards = all(kit, user).await?;
    if lang == Lang::En {
        let known: HashSet<String> = serde_json::from_str::<Vec<CardInput>>(START)?.into_iter().map(|c| c.title).collect();
        cards.retain(|c| c.kind == "kategorie" && !known.contains(&c.title));
        cards.iter_mut().for_each(|c| c.chosen = false);
        let start = serde_json::from_str::<Vec<CardInput>>(START_EN)?;
        cards.splice(0..0, start.into_iter().map(|c| Card { id: 0, kind: c.kind, title: c.title, hint: c.hint, question: c.question, chosen: c.chosen }));
    }
    for c in cards {
        match c.kind.as_str() {
            "wahrheit" => dares.push((Penalty::Wahrheit, c.title)),
            "pflicht" => dares.push((Penalty::Pflicht, c.title)),
            "ersatz" => dares.push((Penalty::Ersatz, c.title)),
            "kategorie" => {
                if c.chosen { chosen.push(c.title.clone()); }
                categories.push(Category { title: c.title, hint: c.hint, question: Some(c.question) });
            }
            _ => {}
        }
    }
    if !dares.iter().any(|d| d.0 == Penalty::Ersatz) {
        let start = serde_json::from_str::<Vec<CardInput>>(START)?;
        dares.extend(start.into_iter().filter(|c| c.kind == "ersatz").map(|c| (Penalty::Ersatz, c.title)));
    }
    Ok((categories, chosen, dares))
}

/// Vorrat an Schlagzeilen. Manche Anlässe haben eigene. Hat der Spielleiter alle gelöscht, gelten die aus dem Startsatz. Abschalten geht in den Einstellungen.
pub async fn headlines(db: &SqlitePool, user_id: i64, occasion: &str, lang: Lang) -> anyhow::Result<Vec<String>> {
    if let Some(o) = crate::anlass::all(lang).iter().find(|o| o.key == occasion && !o.headlines.is_empty()) {
        return Ok(o.headlines.clone());
    }
    let supplied = |start: &str| anyhow::Ok(serde_json::from_str::<Vec<CardInput>>(start)?.into_iter().filter(|c| c.kind == "schlagzeile").map(|c| c.title).collect());
    if lang == Lang::En {
        return supplied(START_EN);
    }
    let own: Vec<String> = sqlx::query_scalar("SELECT title FROM cards WHERE user_id = ? AND kind = 'schlagzeile' AND deleted_at IS NULL ORDER BY id").bind(user_id).fetch_all(db).await?;
    if !own.is_empty() {
        return Ok(own);
    }
    supplied(START)
}

/// Merkt sich die Auswahl für das nächste Spiel.
pub async fn remember(kit: &Kit, user: &CurrentUser, chosen: &[String]) -> AppResult<()> {
    sqlx::query("UPDATE cards SET chosen = title IN (SELECT value FROM json_each(?)) WHERE user_id = ? AND kind = 'kategorie' AND deleted_at IS NULL")
        .bind(serde_json::to_string(chosen)?).bind(user.id)
        .execute(&kit.db)
        .await?;
    Ok(())
}

async fn list(State(kit): State<Kit>, user: CurrentUser) -> AppResult<Json<Vec<Card>>> {
    Ok(Json(all(&kit, &user).await?))
}

async fn create(State(kit): State<Kit>, user: CurrentUser, Json(input): Json<CardInput>) -> AppResult<StatusCode> {
    let input = input.check()?;
    insert(&mut *kit.db.acquire().await?, user.id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update(State(kit): State<Kit>, user: CurrentUser, Path(id): Path<i64>, Json(input): Json<CardInput>) -> AppResult<StatusCode> {
    let c = input.check()?;
    let done = sqlx::query("UPDATE cards SET kind = ?, title = ?, hint = ?, question = ? WHERE id = ? AND user_id = ? AND deleted_at IS NULL")
        .bind(c.kind).bind(c.title).bind(c.hint).bind(c.question).bind(id).bind(user.id)
        .execute(&kit.db)
        .await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

async fn remove(State(kit): State<Kit>, user: CurrentUser, Path(id): Path<i64>) -> AppResult<StatusCode> {
    set_deleted(&kit, &user, id, true).await
}

async fn restore(State(kit): State<Kit>, user: CurrentUser, Path(id): Path<i64>) -> AppResult<StatusCode> {
    set_deleted(&kit, &user, id, false).await
}

async fn set_deleted(kit: &Kit, user: &CurrentUser, id: i64, deleted: bool) -> AppResult<StatusCode> {
    let done = sqlx::query(
        "UPDATE cards SET deleted_at = CASE WHEN ?1 THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END
         WHERE id = ?2 AND user_id = ?3 AND (deleted_at IS NULL) = ?1",
    )
    .bind(deleted)
    .bind(id)
    .bind(user.id)
    .execute(&kit.db)
    .await?;
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

async fn export_csv(State(kit): State<Kit>, user: CurrentUser) -> AppResult<Response> {
    csv_download("karten", &["Art", "Text", "Hinweis", "Feste Frage"], all(&kit, &user).await?.into_iter().map(|c| vec![c.kind, c.title, c.hint, c.question]))
}

async fn export_json(State(kit): State<Kit>, user: CurrentUser) -> AppResult<Response> {
    json_download("karten", &all(&kit, &user).await?)
}

/// CSV mit den Spalten Art und Text, auf Wunsch Hinweis und Feste Frage, wie sie der eigene Export schreibt.
#[derive(Clone)]
pub struct Import;

fn key(kind: &str, title: &str) -> String {
    format!("{kind}|{}", title.to_lowercase())
}

impl Importer for Import {
    type Item = CardInput;

    fn parse(&self, file: &ImportFile) -> AppResult<Vec<Result<CardInput, String>>> {
        let table = file.csv()?;
        let (kind, title, hint, question) = (table.require(&["Art"])?, table.require(&["Text"])?, table.column(&["Hinweis"]), table.column(&["Feste Frage"]));
        let cell = |row: &bauhaus_kit::transfer::Row, column| row.get(column).unwrap_or_default().to_string();
        Ok(table
            .rows
            .iter()
            .map(|row| CardInput { kind: cell(row, Some(kind)), title: cell(row, Some(title)), hint: cell(row, hint), question: cell(row, question), chosen: true }.check().map_err(|e| e.to_string()))
            .collect())
    }

    fn describe(&self, item: &CardInput) -> (String, String) {
        (item.title.clone(), item.kind.clone())
    }

    fn key(&self, item: &CardInput) -> String {
        key(&item.kind, &item.title)
    }

    async fn existing(&self, db: &mut SqliteConnection, user: &CurrentUser) -> AppResult<HashSet<String>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT kind, title FROM cards WHERE user_id = ? AND deleted_at IS NULL").bind(user.id).fetch_all(db).await?;
        Ok(rows.iter().map(|(k, t)| key(k, t)).collect())
    }

    async fn insert(&self, db: &mut SqliteConnection, user: &CurrentUser, item: &CardInput) -> AppResult<()> {
        insert(db, user.id, item).await
    }
}

#[cfg(test)]
mod tests {
    use bauhaus_kit::testing::{call, config};
    use serde_json::json;

    #[tokio::test]
    async fn startsatz_ist_vollstaendig_und_kommt_nur_einmal() {
        let (_, app, ..) = crate::build(config("start")).await.unwrap();
        let (_, cards) = call(&app, "alice", "GET", "/api/karten", None).await;
        let count = |kind: &str| cards.as_array().unwrap().iter().filter(|c| c["kind"] == kind).count();
        assert_eq!((count("kategorie"), count("wahrheit"), count("pflicht"), count("ersatz"), count("schlagzeile")), (21, 20, 20, 20, 34));
        assert_eq!(cards.as_array().unwrap().iter().filter(|c| c["kind"] == "kategorie" && c["chosen"] == true).count(), 10);
        for c in cards.as_array().unwrap() {
            assert_eq!(call(&app, "alice", "DELETE", &format!("/api/karten/{}", c["id"]), None).await.0, 204);
        }
        assert_eq!(call(&app, "alice", "GET", "/api/karten", None).await.1, json!([]), "Gelöschtes kommt nicht zurück");
        assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await.0, 400, "ohne Kategorien kein Spiel");
    }

    /// Pflichttest für jeden Bereich: Ein zweiter Nutzer darf nichts sehen und nichts ändern.
    #[tokio::test]
    async fn zweiter_nutzer_kommt_nicht_an_fremde_daten() {
        let (_, app, ..) = crate::build(config("isolation")).await.unwrap();
        call(&app, "alice", "GET", "/api/karten", None).await;
        assert_eq!(call(&app, "alice", "POST", "/api/karten", Some(json!({ "kind": "wahrheit", "title": "Nur für Alice" }))).await.0, 204);
        let (_, cards) = call(&app, "alice", "GET", "/api/karten", None).await;
        let path = format!("/api/karten/{}", cards.as_array().unwrap().last().unwrap()["id"]);

        let (_, export) = call(&app, "bob", "GET", "/api/export.json", None).await;
        assert!(!export.to_string().contains("Nur für Alice"));
        assert_eq!(call(&app, "bob", "PUT", &path, Some(json!({ "kind": "wahrheit", "title": "x" }))).await.0, 404);
        assert_eq!(call(&app, "bob", "DELETE", &path, None).await.0, 404);
        assert_eq!(call(&app, "alice", "DELETE", &path, None).await.0, 204);
        assert_eq!(call(&app, "bob", "GET", "/api/trash", None).await.1, json!([]));
        assert_eq!(call(&app, "bob", "POST", &format!("{path}/restore"), None).await.0, 404);
        assert_eq!(call(&app, "alice", "POST", &format!("{path}/restore"), None).await.0, 204);
    }

    #[tokio::test]
    async fn eingaben_werden_geprueft() {
        let (_, app, ..) = crate::build(config("eingaben")).await.unwrap();
        for bad in [json!({ "kind": "wahrheit", "title": "  " }), json!({ "kind": "tanzen", "title": "a" }), json!({ "kind": "kategorie", "title": "a".repeat(41) })] {
            let (status, body) = call(&app, "alice", "POST", "/api/karten", Some(bad)).await;
            assert_eq!(status, 400);
            assert!(body["message"].is_string());
        }
    }

    #[test]
    fn beide_sprachen_haben_gleich_viele_karten() {
        let read = |s: &str| serde_json::from_str::<Vec<super::CardInput>>(s).unwrap().into_iter().map(|c| c.check().unwrap()).collect::<Vec<_>>();
        let (de, en) = (read(super::START), read(super::START_EN));
        assert_eq!(de.len(), en.len());
        for (d, e) in de.iter().zip(&en) {
            assert_eq!((&d.kind, d.chosen, d.question.is_empty()), (&e.kind, e.chosen, e.question.is_empty()), "{}", e.title);
            assert_eq!(d.title.contains("{Name}"), e.title.contains("{Name}"), "{}", e.title);
        }
    }

    #[test]
    fn vorhandene_konten_bekommen_dieselben_neuen_karten() {
        let update = include_str!("../migrations/0007_schlagzeilen.sql");
        let cards: Vec<serde_json::Value> = serde_json::from_str(super::START).unwrap();
        let headlines: Vec<_> = cards.iter().filter(|c| c["kind"] == "schlagzeile").map(|c| c["title"].as_str().unwrap()).collect();
        assert_eq!(headlines.len(), update.matches("\n    ('").count());
        assert!(headlines.iter().all(|h| update.contains(&format!("('{h}')"))));
        let price = cards.iter().find(|c| c["title"] == "Preis schätzen").unwrap();
        assert!(update.contains(price["hint"].as_str().unwrap()) && price["chosen"] == false);
    }

    /// Stellt den Stand vor der Migration nach und lässt sie noch einmal laufen.
    #[tokio::test]
    async fn neue_kategorien_kommen_auch_in_ein_offenes_spiel() {
        let (kit, app, ..) = crate::build(config("wuerze")).await.unwrap();
        call(&app, "alice", "GET", "/api/karten", None).await;
        sqlx::raw_sql(
            "DELETE FROM cards WHERE kind = 'kategorie' AND chosen = 1;
             UPDATE cards SET title = 'Unser Jahr 2026' WHERE title = 'Unser Jahr';
             UPDATE cards SET hint = 'Von mir geändert' WHERE title = 'Verborgene Talente';
             DELETE FROM cards WHERE title = 'Preis schätzen';
             ALTER TABLE cards DROP COLUMN chosen;",
        )
        .execute(&kit.db)
        .await
        .unwrap();
        let old: Vec<(String, String)> = sqlx::query_as("SELECT title, hint FROM cards WHERE title IN ('Unser Jahr 2026', 'So fing alles an', 'Verborgene Talente') ORDER BY id").fetch_all(&kit.db).await.unwrap();
        let categories: Vec<_> = old.iter().map(|(title, hint)| json!({ "title": title, "hint": hint })).collect();
        let state = json!({ "phase": "lobby", "code": "ABCD", "next_id": 4294967295u32, "categories": categories, "players": [{ "tasks": [{ "category": 1, "question": { "title": "Schon da" } }, { "category": 0, "question": null }] }] });
        sqlx::query("INSERT INTO games (code, user_id, state, updated_at) VALUES ('ABCD', 1, ?, 5)").bind(state.to_string()).execute(&kit.db).await.unwrap();
        sqlx::raw_sql(include_str!("../migrations/0004_wuerze.sql")).execute(&kit.db).await.unwrap();

        let (_, cards) = call(&app, "alice", "GET", "/api/karten", None).await;
        let chosen: Vec<_> = cards.as_array().unwrap().iter().filter(|c| c["kind"] == "kategorie" && c["chosen"] == true).map(|c| c["title"].as_str().unwrap()).collect();
        assert_eq!((chosen.len(), chosen[0]), (11, "Verborgene Talente"), "selbst geänderte Karten bleiben ausgewählt");
        assert_eq!(cards.as_array().unwrap().iter().filter(|c| c["kind"] == "kategorie").count(), 20);
        let after: String = sqlx::query_scalar("SELECT state FROM games").fetch_one(&kit.db).await.unwrap();
        let after: serde_json::Value = serde_json::from_str(&after).unwrap();
        let titles: Vec<_> = after["categories"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["Red Flags", "So fing alles an", "Verborgene Talente", "Unser Jahr 2026", "Dating-Desaster"], "zu „So fing alles an“ gibt es schon eine Frage");
        assert_eq!((&after["players"], &after["next_id"]), (&state["players"], &state["next_id"]));
    }
}
