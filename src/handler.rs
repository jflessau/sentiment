use crate::{
    AppState,
    db::{Sentiment, create_sentiment, get_sentiments},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, Redirect},
};
use axum_extra::extract::{CookieJar, cookie::Cookie};
use tracing::{error, trace};
use uuid::Uuid;

const COOKIE_KEY: &str = "sub";

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn get(
    Path(content_id): Path<String>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> Html<String> {
    let content_id = content_id.trim();
    let sub = jar.get(COOKIE_KEY).map(|v| v.value().to_string());

    trace!(
        "serving sentiments for {content_id}, sub: {sub}",
        sub = sub.clone().unwrap_or("unknown".to_string())
    );

    match get_sentiments(state.conn, &state.sentiments, content_id, &sub).await {
        Err(err) => {
            error!("failed to serve for {content_id}, sub: {sub:?}, error {err:#?}");
            Html("".to_string())
        }
        Ok(sentiments) => html(content_id, &sentiments),
    }
}

pub async fn create(
    Path((content_id, sentiment)): Path<(String, String)>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, Redirect), StatusCode> {
    let id = content_id.trim();

    // read or create sub id

    let sub = jar
        .get(COOKIE_KEY)
        .map(|v| v.value().to_string())
        .unwrap_or(Uuid::new_v4().to_string());

    // create sentiment

    if let Err(err) =
        create_sentiment(state.conn, &state.sentiments, &sentiment, &content_id, &sub).await
    {
        error!(
            "failed to create sentiment for {content_id}, sub: {sub}, sentiment: {sentiment}, error: {err:?}"
        );
    }

    // set cookie and redirect to get handler route

    Ok((
        jar.add(Cookie::new("sub", sub.to_string())),
        Redirect::to(&format!("/sentiments/{id}")),
    ))
}

pub async fn example() -> Html<String> {
    Html(
        r#"
            <!DOCTYPE html>
            <html>
                <body style="height: fit-content; padding: 0; margin: 0;">
                    <h1>Sentiment</h1>
                    <p>Lorem ipsum dolor sit amet.</p>
                    <iframe style="border: none; width: 100%; height: auto;"
                            src="/sentiments/test"
                            title="sentiments">
                    </iframe>
                </body>
            </html>
        "#
        .to_string(),
    )
}

fn html(content_id: &str, sentiments: &[Sentiment]) -> Html<String> {
    let sentiments =sentiments
        .iter()
        .map(|s| {
            let style = if s.applied { "color: white; background: blue;" } else { "color: black; background: white;" };

            format!(
                r#"
                    <button
                        formaction="/sentiments/{content_id}/{label}"
                        formmethod="post"
                        style="font:monospace; font-size: inherit; border: 1px solid gray; border-radius: 6px; cursor: pointer; {style}; padding: 0.25rem 0.5rem;"
                    >
                        {label} <small>{count}</small>
                    </button>
                "#,
                label = s.label,
                count = s.count
            )
        })
        .collect::<String>();

    Html(format!(
        r#"
        <!doctype html>
            <html>
                <head><meta charset="utf-8"></head>
                <body style="margin: 0; padding: 0;">
                    <form style="display: flex; flex-direction: row; gap: 0.5rem; flex-wrap: wrap; font-size: 1.2rem;">
                        {sentiments}
                    </form>
                </body>
            </html>
        "#
    ))
}
