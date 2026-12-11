use std::sync::Arc;

use intime_server::config::ServerConfig;
use intime_server::db::ServerStorage;
use intime_server::http::serve;
use intime_server::worker::spawn_background_worker;
use intime_server::ServerState;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let config = ServerConfig::from_env();
    let storage = ServerStorage::open(&config.db_path).expect("Failed to open server SQLite DB");
    let state = Arc::new(ServerState::new(config.clone(), storage));

    let (key_count, _) = state.embedder.key_stats();
    let eff_debounce = state.effective_debounce_secs();
    println!(
        "[intime_server] listening on http://{} | dashboard=http://{}/ | db={} | model={} | debounce={}s | poll={}s | keys={}",
        config.bind_addr,
        config.bind_addr,
        config.db_path.display(),
        config.embedding_model,
        eff_debounce,
        config.poll_interval_secs,
        key_count
    );

    state.push_event(
        "ok",
        "system",
        format!(
            "Сервер запущено на http://{} (debounce={}с, ключі={})",
            config.bind_addr, eff_debounce, key_count
        ),
    );

    spawn_background_worker(Arc::clone(&state));

    let listener = TcpListener::bind(&config.bind_addr)
        .await
        .expect("Failed to bind TCP listener");

    if let Err(err) = serve(listener, state).await {
        eprintln!("[intime_server] fatal error: {err}");
        std::process::exit(1);
    }
}
