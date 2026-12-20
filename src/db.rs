use anyhow::{Result, bail};
use tracing::{debug, error, info, warn};
use turso::{Connection, Value};

pub async fn run_migrations(conn: &Connection, sentiments: &[String]) -> Result<(), anyhow::Error> {
    // create sentiment table

    conn.execute(
        r#"
            CREATE TABLE IF NOT EXISTS
                sentiment (
                    label TEXT PRIMARY KEY CHECK(TRIM(label) = label AND LENGTH(label) > 0),
                    position INTEGER UNIQUE
                )
        "#,
        (),
    )
    .await
    .inspect_err(|e| error!("failed to create sentiment table, error: {e:?}"))?;

    // create feedback table

    conn.execute(
        r#"
            CREATE TABLE IF NOT EXISTS
                feedback (
                    content_id TEXT,
                    sentiment TEXT REFERENCES sentiment(text) ON DELETE CASCADE,
                    sub TEXT CHECK(TRIM(sub) = sub AND LENGTH(sub) > 32),
                    timestamp_utc INTEGER
                )
        "#,
        (),
    )
    .await
    .inspect_err(|e| error!("failed to create feedback table, error: {e:?}"))?;

    // create unique index on feedback per user, url and sentiment

    conn.execute(
        r#"
            CREATE UNIQUE INDEX IF NOT EXISTS unique_feedback ON feedback(content_id, sentiment, sub)
        "#,
        (),
    )
    .await
    .inspect_err(|e| error!("failed to create unique feedback index, error: {e:?}"))?;

    // insert sentiments

    let mut start_position = 0;
    let mut stmt = conn
        .prepare("SELECT position FROM sentiment ORDER BY position DESC LIMIT 1")
        .await?;
    if let Some(row) = stmt.query(()).await?.next().await? {
        let v = row.get_value(0)?;
        let Value::Integer(max) = v else {
            bail!("failed to get max sentiment position for upsert");
        };
        start_position = max + 1;
    };

    for (n, s) in sentiments.iter().enumerate() {
        let mut stmt = conn
            .prepare(
                "INSERT INTO sentiment (label, position) VALUES(?1, ?2) ON CONFLICT DO NOTHING",
            )
            .await
            .inspect_err(|e| error!("failed to insert sentiment {s} at {n}, error: {e:?}"))?;

        let pos = (start_position + n as i64).to_string();
        stmt.execute([s, pos.as_str()]).await?;

        debug!("sentiment {s} upserted in db at position {n}");
    }

    let mut stmt = conn
        .prepare("SELECT position FROM sentiment ORDER BY position DESC LIMIT 1")
        .await?;
    if let Some(row) = stmt.query(()).await?.next().await? {
        let v = row.get_value(0)?;
        let Value::Integer(max) = v else {
            bail!("failed to get max sentiment position for upsert");
        };
        info!("max pos: {max}");
    };

    Ok(())
}

#[derive(Debug)]
pub struct SentimentDb {
    pub label: String,
    pub position: i64,
}

#[derive(Debug)]
pub struct FeedbackDb {
    sentiment: String,
    sub: String,
}

#[derive(Debug)]
pub struct Sentiment {
    pub label: String,
    pub position: i64,
    pub count: i64,
    pub applied: bool,
}

pub async fn get_sentiments(
    conn: Connection,
    available: &[String],
    content_id: &str,
    sub: &Option<String>,
) -> Result<Vec<Sentiment>> {
    let query = "select sentiment, sub from feedback where content_id = ?1";
    let mut stmnt = conn.prepare(query).await?;
    let mut feedback_rows = stmnt.query([content_id]).await?;

    let mut fb = vec![];
    loop {
        let Some(r) = feedback_rows.next().await? else {
            break;
        };
        let Value::Text(sentiment) = r.get_value(0)? else {
            bail!("col 0 must be text")
        };
        let Value::Text(sub) = r.get_value(1)? else {
            bail!("col 1 must be text")
        };

        fb.push(FeedbackDb { sentiment, sub })
    }

    let query = "select label, position from sentiment";
    let mut stmnt = conn.prepare(query).await?;
    let mut sentiment_rows = stmnt.query(()).await?;

    let mut res = vec![];
    loop {
        let Some(r) = sentiment_rows.next().await? else {
            break;
        };

        let Value::Text(label) = r.get_value(0)? else {
            bail!("col 0 must be text")
        };
        let Value::Integer(position) = r.get_value(1)? else {
            bail!("col 1 must be int")
        };

        if !available.contains(&label) {
            continue;
        }

        let count = fb.iter().filter(|fb| fb.sentiment == label).count() as i64;
        let applied = fb
            .iter()
            .filter(|fb| fb.sentiment == label)
            .find(|fb| sub.as_ref().map(|s| *s == fb.sub).unwrap_or(false))
            .is_some();

        res.push(Sentiment {
            label,
            position,
            count,
            applied,
        });
    }

    Ok(res)
}

pub async fn create_sentiment(
    conn: Connection,
    available: &[String],
    label: &String,
    content_id: &str,
    sub: &String,
) -> Result<()> {
    if !available.contains(label) {
        warn!("{label} is no longer available, skipping insert");
        return Ok(());
    }

    let query = "select sub from feedback where sub = ?1 and content_id = ?2 and sentiment = ?3";
    let mut stmnt = conn.prepare(query).await?;
    let mut rows = stmnt.query([sub, content_id, label]).await?;

    if rows.next().await?.is_some() {
        info!("deleting sentiment {label} for {content_id} from {sub}");
        let query = "delete from feedback where sub = ?1 and content_id = ?2 and sentiment = ?3";
        let mut stmnt = conn.prepare(query).await?;
        stmnt.execute([sub, content_id, label]).await?;

        return Ok(());
    }

    let query = r#"
        INSERT INTO
            feedback
        (
            content_id,
            sentiment,
            sub,
            timestamp_utc
        )
        VALUES (?1, ?2, ?3, UNIXEPOCH()) ON CONFLICT DO NOTHING
    "#;

    let mut query = conn.prepare(query).await?;
    query.execute([content_id, label, sub]).await?;

    info!("stored sentiment {label} for {content_id} from {sub}");

    Ok(())
}
