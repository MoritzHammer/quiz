//! Wem eine Anfrage gehört: dem Platz eines Handys oder dem Quiz der Spielleitung. Beide nennen es mit `?code=ABCD`.

use axum::{extract::{FromRequestParts, Query}, http::{header, request::Parts, HeaderMap}};
use bauhaus_kit::{AppError, AppResult, CurrentUser};
use serde::Deserialize;

use super::Spiele;

/// Ein Handy kann in mehreren Quizzen sitzen, je Quiz ein Cookie `quiz_mit_CODE`.
/// Vor Version 0.2 gab es nur `quiz_mit` mit `CODE.schlüssel`. Diese Plätze gelten weiter.
pub const COOKIE: &str = "quiz_mit";

#[derive(Default, Deserialize)]
struct Wanted {
    code: Option<String>,
}

fn wanted(parts: &Parts) -> Option<String> {
    let Query(input) = Query::<Wanted>::try_from_uri(&parts.uri).unwrap_or_default();
    input.code.map(|c| c.trim().to_uppercase()).filter(|c| !c.is_empty())
}

/// Der Platz im Quiz `code`, ohne Angabe der erste, der noch gilt.
pub fn seat(spiele: &Spiele, headers: &HeaderMap, code: Option<&str>) -> Option<Seat> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .filter(|(name, _)| name.strip_prefix(COOKIE).is_some_and(|rest| rest.is_empty() || rest.starts_with('_')))
        .filter_map(|(_, value)| value.split_once('.'))
        .filter(|(own, _)| code.is_none_or(|c| c == *own))
        .find(|(own, token)| spiele.read(own, |g| g.by_token(token).map(|_| ())).is_some())
        .map(|(own, token)| Seat(own.into(), token.into()))
}

/// Code und Schlüssel eines Handys, das mitspielt.
pub struct Seat(pub String, pub String);

impl FromRequestParts<Spiele> for Seat {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, spiele: &Spiele) -> AppResult<Self> {
        seat(spiele, &parts.headers, wanted(parts).as_deref()).ok_or(AppError::NotFound)
    }
}

/// Steht an den Wegen, auf denen statt der Anmeldung die Rolle des Admin-Handys zählt.
#[derive(Clone)]
pub struct ByPhone;

/// Code des Quiz, das die Spielleitung meint. Ohne Angabe geht es nur, solange es genau eines gibt.
pub struct Own(pub String);

impl FromRequestParts<Spiele> for Own {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, spiele: &Spiele) -> AppResult<Self> {
        if parts.extensions.get::<ByPhone>().is_some() {
            let Seat(code, token) = Seat::from_request_parts(parts, spiele).await?;
            spiele.read(&code, |g| Some(g.check_admin(&token).map(|_| ()))).ok_or(AppError::NotFound)??;
            return Ok(Self(code));
        }
        let user = CurrentUser::from_request_parts(parts, spiele).await?;
        let mut codes = spiele.codes_of(user.id);
        if let Some(code) = wanted(parts) {
            codes.retain(|c| *c == code);
        }
        match codes.len() {
            0 => Err(AppError::NotFound),
            1 => Ok(Self(codes.remove(0))),
            _ => Err(AppError::Conflict("Du hast mehrere Quizze offen. Such eins aus.".into())),
        }
    }
}
