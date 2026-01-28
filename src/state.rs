#![allow(dead_code)]
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;
use crate::models::game::{GameManager, Game};

/// 全局游戏管理器实例
pub static GAME_MANAGER: once_cell::sync::Lazy<Arc<RwLock<GameManager>>> = 
    once_cell::sync::Lazy::new(|| {
        Arc::new(RwLock::new(GameManager::new()))
    });

/// 活跃的WebSocket连接映射 (player_id -> sender)
pub type WsConnections = Arc<RwLock<HashMap<Uuid, String>>>;
pub static WS_CONNECTIONS: once_cell::sync::Lazy<WsConnections> = 
    once_cell::sync::Lazy::new(|| {
        Arc::new(RwLock::new(HashMap::new()))
    });

/// 通过游戏ID获取游戏实例的辅助函数
pub async fn get_game_by_id(game_id: &str) -> Option<Arc<RwLock<Game>>> {
    let manager = GAME_MANAGER.read().await;
    manager.get_game(game_id)
}

/// 广播游戏状态给房间内所有玩家
pub async fn broadcast_game_state(game_id: &str) {
    
    if let Some(_game_arc) = get_game_by_id(game_id).await {
        // 当前实现中不保存可直接发送的 Sender，因此广播逻辑留空。
        // 将来可以改为存储可发送句柄并在此处完成广播。
        return;
    }
}