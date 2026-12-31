//! Die Seiten unter `/mit` nennen ihre Skripte und Styles mit Version, wie es das Kit für die Startseite schon tut.
//! Sonst behält ein Browser oder ein Proxy nach einem Update das alte `mit.js` und lädt den Rest neu. Dann laufen zwei
//! Versionen gemischt, und auf dem Handy steht HTML als Text oder gar nichts mehr.

use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use bauhaus_kit::{assets, AppResult};

const MAX_PAGE: usize = 1024 * 1024;

pub async fn versioned(mut req: Request, next: Next) -> AppResult<Response> {
    let path = req.uri().path();
    if !path.starts_with("/mit/") || !path.ends_with(".html") {
        return Ok(next.run(req).await);
    }
    let version = assets::version::<crate::Web>();
    let etag = format!("\"{version}\"");
    let known = req.headers_mut().remove(header::IF_NONE_MATCH);
    // Umschreiben geht nur im Klartext.
    req.headers_mut().remove(header::ACCEPT_ENCODING);
    let (mut head, body) = next.run(req).await.into_parts();
    if head.status != StatusCode::OK {
        return Ok(Response::from_parts(head, body));
    }
    head.headers.insert(header::ETAG, HeaderValue::from_str(&etag).map_err(anyhow::Error::from)?);
    head.headers.remove(header::CONTENT_LENGTH);
    if known.and_then(|v| v.to_str().map(|v| v.contains(&etag)).ok()).unwrap_or_default() {
        head.status = StatusCode::NOT_MODIFIED;
        return Ok(Response::from_parts(head, Body::empty()));
    }
    let page = to_bytes(body, MAX_PAGE).await.map_err(anyhow::Error::from)?;
    let mut page = String::from_utf8_lossy(&page).into_owned();
    for end in [".js\"", ".css\""] {
        page = page.replace(end, &format!("{}?v={version}\"", end.trim_end_matches('"')));
    }
    Ok((head, page).into_response())
}
