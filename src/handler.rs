use crate::{
    AppState,
    db::{Sentiment, get_sentiments},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, Redirect},
};
use axum_extra::extract::{CookieJar, cookie::Cookie};
use tracing::{debug, error, info};

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn get(
    Path(content_id): Path<String>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> Html<String> {
    let content_id = content_id.trim();
    let sub_id = jar.get("session_id").map(|v| v.value().to_string());

    debug!(
        "serving sentiments for {content_id}, sub: {sub}",
        sub = sub_id.clone().map(|s| s).unwrap_or("unknown".to_string())
    );

    match get_sentiments(state.conn, &state.sentiments, content_id, &sub_id).await {
        Err(err) => {
            error!("failed to server for {content_id}, sub: {sub_id:?}, error {err:#?}");
            Html("".to_string())
        }
        Ok(sentiments) => html(&content_id, &sentiments),
    }
}

pub async fn create(
    Path((id, sentiment)): Path<(String, String)>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, Redirect), StatusCode> {
    let id = id.trim();

    info!("storing sentiment '{sentiment}' for {id}");

    let sub_id = uuid::Uuid::new_v4();
    Ok((
        jar.add(Cookie::new("sub_id", sub_id.to_string())),
        Redirect::to(&format!("/sentiments/{id}")),
    ))
}

fn html(content_id: &str, sentiments: &Vec<Sentiment>) -> Html<String> {
    let sentiments =sentiments
        .iter()
        .map(|s| {
            let disabled = s.applied.then_some("disabled").unwrap_or("");
            let style = s.applied.then_some("color: white; background: blue; border: none; border-radius: 3px;")
                .unwrap_or("color: blue; background: white;");

            format!(
                r#"
                    <button
                        {disabled}
                        formaction="/sentiments/{content_id}/{label}"
                        formmethod="post"
                        style="font:monospace; border: none; border-radius: 3px; cursor: pointer; {style}"
                    >
                        {label}
                    </button>
                "#,
                label = s.label
            )
        })
        .collect::<String>();

    Html(format!(
        r#"
                <form style="display: flex; flex-direction: row; gap: 0.5rem; font-size: 1rem;">
                    {sentiments}
                </form>
            "#
    ))
}
