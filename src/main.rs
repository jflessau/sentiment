pub mod db;
pub mod handler;

use axum::{
    Router,
    routing::{get, post},
};
use dotenv;
use std::collections::HashSet;
use std::env::var as env_var;
use std::net::SocketAddr;
use tokio::net::ToSocketAddrs;
use tracing::{error, info};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use turso::{Builder, Connection};

#[derive(Clone)]
pub struct AppState {
    conn: Connection,
    sentiments: Vec<String>,
}

impl AppState {
    pub fn new(conn: Connection, sentiments: Vec<String>) -> Self {
        Self { conn, sentiments }
    }
}

#[tokio::main]
async fn main() {
    // load env vars

    dotenv::dotenv().ok();
    let rust_log = env_var("RUST_LOG").unwrap_or_else(|_| "warn,sentiment=debug".into());
    let host = env_var("HOST").unwrap_or("0.0.0.0".to_string());
    let port = env_var("PORT").unwrap_or("1313".to_string());
    let sentiments =
        env_var("SENTIMENTS").unwrap_or("👍, 👎, 👋, 🤔, 🚀, 🤮, 👌, 💯, 😎, 🤖".to_string());
    let db_file = env_var("DB_FILE").unwrap_or("data/turso.db".to_string());

    // setup logging

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(rust_log))
        .with(tracing_subscriber::fmt::layer())
        .init();
    info!("starting server on {host}:{port}");
    info!("reading db file at {db_file}");

    // parse sentiments

    let mut seen = HashSet::new();
    let sentiments = sentiments
        .split(",")
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| seen.insert(s.clone()))
        .filter(|s| s.len() > 0 && s.len() < 256)
        .collect::<Vec<String>>();

    info!("sentiments: {sentiments:?}");

    // parse address

    let Ok(addr) = format!("{host}:{port}").parse::<SocketAddr>() else {
        panic!("failed to parse address from host {host} and port {port}");
    };

    // connect to db

    let db_res = Builder::new_local(&db_file).build().await;
    let Ok(db) = db_res else {
        panic!("failed to read db file, error: {db_res:#?}");
    };

    match db.connect() {
        Err(err) => {
            error!("failed to connect to db, error: {err:#?}");
            return;
        }
        Ok(conn) => {
            if let Err(err) = db::run_migrations(&conn, &sentiments).await {
                panic!("migrations failed, error: {err:#?}");
            };

            let state = AppState::new(conn, sentiments);
            serve(addr, state).await
        }
    }
}

pub async fn serve<A: ToSocketAddrs>(addr: A, state: AppState) {
    // setup router

    let router = Router::new()
        .route("/health", get(handler::health))
        .route("/example", get(handler::example))
        .route("/sentiments/{id}", get(handler::get))
        .route("/sentiments/{id}/{sentiment}", post(handler::create))
        .with_state(state);

    // start server

    match tokio::net::TcpListener::bind(addr).await {
        Err(err) => error!("failed to bind address, error: {err:#?}"),
        Ok(listener) => axum::serve(listener, router)
            .await
            .map_err(|err| error!("failed to start server, error: {err:#?}"))
            .expect("unexpected server exit"),
    }
}
