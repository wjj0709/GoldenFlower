mod models;
mod handlers;
mod utils;
mod state;
mod config;

use salvo::prelude::*;
use tracing::Level;

#[tokio::main]
async fn main() {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .init();

    // 创建路由：API路由 + 静态文件路由 + WebSocket路由
    let router = Router::new()
        // 游戏API
        .push(Router::with_path("api/create_game").post(handlers::create_game))
        .push(Router::with_path("api/join_game").post(handlers::join_game))
        .push(Router::with_path("api/start_game").post(handlers::start_game))
        .push(Router::with_path("api/player_action").post(handlers::player_action))
        .push(Router::with_path("api/game_status/<game_id>").get(handlers::get_game_status))
        // WebSocket连接
        .push(Router::with_path("ws/<game_id>/<player_id>").get(handlers::websocket_handler))
        // 静态文件服务（放在最后，作为回退）
        .push(
            Router::with_path("<**path>").get(
                StaticDir::new(["static"])
                    .defaults("index.html")
                    .auto_list(false),
            )
        );

    // 启动服务器
    let acceptor = TcpListener::new("127.0.0.1:5800").bind().await;
    Server::new(acceptor).serve(router).await;
}