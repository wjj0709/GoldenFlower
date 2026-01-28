//! 游戏请求处理程序
//! 处理游戏相关的HTTP请求和WebSocket连接

use salvo::prelude::*;
use salvo::websocket::{Message, WebSocketUpgrade, WebSocket};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::models::game::{GameManager, SharedGameManager};
use crate::models::player::{PlayerAction};
use crate::config::{MIN_PLAYERS, MAX_PLAYERS};

/// 全局游戏管理器
static GAME_MANAGER: once_cell::sync::Lazy<SharedGameManager> = 
    once_cell::sync::Lazy::new(|| {
        Arc::new(RwLock::new(GameManager::new()))
    });

/// 创建游戏请求
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct CreateGameRequest {
    player_name: String,
    max_players: Option<usize>,
}

/// 创建游戏响应
#[derive(Debug, Serialize)]
struct CreateGameResponse {
    game_id: String,
    player_id: String,
}

/// 加入游戏请求
#[derive(Debug, Deserialize)]
struct JoinGameRequest {
    game_id: String,
    player_name: String,
}

/// 加入游戏响应
#[derive(Debug, Serialize)]
struct JoinGameResponse {
    player_id: String,
    seat_number: usize,
}

/// 玩家动作请求
#[derive(Debug, Deserialize)]
struct PlayerActionRequest {
    player_id: String,
    game_id: String,
    action: PlayerAction,
}

/// 玩家动作响应
#[derive(Debug, Serialize)]
struct PlayerActionResponse {
    success: bool,
    message: String,
}

/// WebSocket连接信息
#[derive(Debug, Serialize, Deserialize)]
struct WebSocketConnection {
    game_id: String,
    player_id: Uuid,
}

/// 创建新游戏
#[handler]
pub async fn create_game(req: &mut Request, res: &mut Response) {
    let body: CreateGameRequest = match req.parse_json().await {
        Ok(data) => data,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的请求数据"));
            return;
        }
    };

    // 验证最大玩家数
    let max_players = body.max_players.unwrap_or(6).clamp(MIN_PLAYERS, MAX_PLAYERS);
    
    let creator_id = Uuid::new_v4();
    let mut manager = GAME_MANAGER.write().await;
    let game_id = manager.create_game(creator_id, max_players);
    
    let response = CreateGameResponse {
        game_id,
        player_id: creator_id.to_string(),
    };
    
    res.render(Json(response));
}

/// 加入游戏
#[handler]
pub async fn join_game(req: &mut Request, res: &mut Response) {
    let body: JoinGameRequest = match req.parse_json().await {
        Ok(data) => data,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的请求数据"));
            return;
        }
    };

    let manager = GAME_MANAGER.read().await;
    let game = match manager.get_game(&body.game_id) {
        Some(game) => game,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json("游戏不存在"));
            return;
        }
    };

    let mut game = game.write().await;
    match game.join_player(body.player_name) {
        Ok(player) => {
            let response = JoinGameResponse {
                player_id: player.id.to_string(),
                seat_number: player.seat_number,
            };
            res.render(Json(response));
        }
        Err(err) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(err));
        }
    }
}

/// 执行玩家动作
#[handler]
pub async fn player_action(req: &mut Request, res: &mut Response) {
    let body: PlayerActionRequest = match req.parse_json().await {
        Ok(data) => data,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的请求数据"));
            return;
        }
    };

    let manager = GAME_MANAGER.read().await;
    let game = match manager.get_game(&body.game_id) {
        Some(game) => game,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json("游戏不存在"));
            return;
        }
    };

    let mut game = game.write().await;
    let player_id = match Uuid::parse_str(&body.player_id) {
        Ok(id) => id,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的玩家ID"));
            return;
        }
    };

    match game.process_player_action(player_id, body.action) {
        Ok(_) => {
            let response = PlayerActionResponse {
                success: true,
                message: "动作执行成功".to_string(),
            };
            res.render(Json(response));
        }
        Err(err) => {
            let response = PlayerActionResponse {
                success: false,
                message: err,
            };
            res.render(Json(response));
        }
    }
}

/// 获取游戏状态
#[handler]
pub async fn get_game_status(req: &mut Request, res: &mut Response) {
    let game_id = match req.query::<&str>("game_id") {
        Some(id) => id.to_string(),
        None => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("缺少游戏ID参数"));
            return;
        }
    };

    let manager = GAME_MANAGER.read().await;
    let game = match manager.get_game(&game_id) {
        Some(game) => game,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json("游戏不存在"));
            return;
        }
    };

    let game = game.read().await;
    let status = game.get_status();
    res.render(Json(status));
}

/// WebSocket连接处理
#[handler]
pub async fn websocket_handler(req: &mut Request, res: &mut Response) {
    let _ = WebSocketUpgrade::new()
        .upgrade(req, res, |ws: WebSocket| async move {
            let mut ws = ws;
            
            // 接收初始连接消息
            while let Some(Ok(msg)) = ws.recv().await {
                // 将消息转换为字符串（使用调试输出并尝试提取引号内文本）
                let dbg = format!("{:?}", msg);
                let text = if let Some(start) = dbg.find('"') {
                    if let Some(end) = dbg.rfind('"') {
                        if end > start { dbg[start+1..end].to_string() } else { dbg.clone() }
                    } else { dbg.clone() }
                } else { dbg.clone() };
                // 解析连接信息
                if let Ok(conn_info) = serde_json::from_str::<WebSocketConnection>(&text) {
                    // 处理WebSocket连接
                    handle_websocket_connection(ws, conn_info).await;
                    break;
                }
            }
        })
        .await;
}

/// 处理WebSocket连接
async fn handle_websocket_connection(
    mut ws: salvo::websocket::WebSocket,
    conn_info: WebSocketConnection,
) {
    // 获取游戏
    let manager = GAME_MANAGER.read().await;
    let game = match manager.get_game(&conn_info.game_id) {
        Some(game) => game,
        None => {
            let _ = ws.send(Message::text("游戏不存在")).await;
            return;
        }
    };

    // 更新玩家连接信息
    {
        let mut game = game.write().await;
        if let Some(player) = game.players.iter_mut()
            .find(|p| p.id == conn_info.player_id) {
            player.connection_id = None;
        }
    }

    // 发送初始游戏状态
    let initial_state = {
        let game = game.read().await;
        serde_json::to_string(&game.get_status()).unwrap()
    };
    let _ = ws.send(Message::text(initial_state)).await;

    // 监听游戏状态变化并广播
    tokio::spawn(async move {
        // 这里可以添加更复杂的状态监听和广播逻辑
        // 简化处理：定期发送游戏状态
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            
            let status = {
                let game = game.read().await;
                game.get_status()
            };
            
            if let Ok(status_str) = serde_json::to_string(&status) {
                let _ = ws.send(Message::text(status_str)).await;
            }
        }
    });
}

/// 启动游戏
#[handler]
pub async fn start_game(req: &mut Request, res: &mut Response) {
    #[derive(Debug, Deserialize)]
    struct StartGameRequest {
        game_id: String,
        player_id: String,
    }

    let body: StartGameRequest = match req.parse_json().await {
        Ok(data) => data,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的请求数据"));
            return;
        }
    };

    let manager = GAME_MANAGER.read().await;
    let game = match manager.get_game(&body.game_id) {
        Some(game) => game,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json("游戏不存在"));
            return;
        }
    };

    let mut game = game.write().await;
    let player_id = match Uuid::parse_str(&body.player_id) {
        Ok(id) => id,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json("无效的玩家ID"));
            return;
        }
    };

    // 检查是否是房主
    if game.creator_id != player_id {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json("只有房主可以开始游戏"));
        return;
    }

    match game.start_game() {
        Ok(_) => {
            res.render(Json("游戏开始成功"));
        }
        Err(err) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(err));
        }
    }
}