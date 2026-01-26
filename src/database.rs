// src/database.rs
use crate::models::*;
use serde_json;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

pub struct Database {
    leaderboard: Arc<RwLock<HashMap<String, LeaderboardEntry>>>,
    player_sessions: Arc<RwLock<HashMap<String, PlayerSession>>>,
    data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSession {
    pub player_id: String,
    pub player_name: String,
    pub room_id: Option<String>,
    pub reconnect_token: String,
    pub last_active: DateTime<Utc>,
    pub is_spectator: bool,
    pub chips: u32,
    pub game_state: Option<GameStateSnapshot>,
}

impl Database {
    pub fn new(data_dir: &str) -> Self {
        // 创建数据目录
        if !Path::new(data_dir).exists() {
            fs::create_dir_all(data_dir).expect("无法创建数据目录");
        }
        
        let leaderboard_path = format!("{}/leaderboard.json", data_dir);
        let leaderboard = if Path::new(&leaderboard_path).exists() {
            let data = fs::read_to_string(&leaderboard_path).unwrap_or_default();
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };
        
        let sessions_path = format!("{}/sessions.json", data_dir);
        let player_sessions = if Path::new(&sessions_path).exists() {
            let data = fs::read_to_string(&sessions_path).unwrap_or_default();
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };
        
        Self {
            leaderboard: Arc::new(RwLock::new(leaderboard)),
            player_sessions: Arc::new(RwLock::new(player_sessions)),
            data_dir: data_dir.to_string(),
        }
    }
    
    pub async fn save_leaderboard(&self) -> Result<(), Box<dyn std::error::Error>> {
        let leaderboard = self.leaderboard.read().await;
        let data = serde_json::to_string_pretty(&*leaderboard)?;
        let path = format!("{}/leaderboard.json", self.data_dir);
        fs::write(path, data)?;
        Ok(())
    }
    
    pub async fn save_sessions(&self) -> Result<(), Box<dyn std::error::Error>> {
        let sessions = self.player_sessions.read().await;
        let data = serde_json::to_string_pretty(&*sessions)?;
        let path = format!("{}/sessions.json", self.data_dir);
        fs::write(path, data)?;
        Ok(())
    }
    
    pub async fn update_player_stats(
        &self, 
        player_id: &str, 
        player_name: &str,
        is_winner: bool,
        profit: i64,
        chips: u32
    ) {
        let mut leaderboard = self.leaderboard.write().await;
        
        let entry = leaderboard.entry(player_id.to_string()).or_insert_with(|| {
            LeaderboardEntry {
                player_id: player_id.to_string(),
                player_name: player_name.to_string(),
                score: 0,
                games_played: 0,
                games_won: 0,
                chips,
                last_updated: Utc::now(),
            }
        });
        
        entry.games_played += 1;
        if is_winner {
            entry.games_won += 1;
        }
        entry.score += profit;
        entry.chips = chips;
        entry.last_updated = Utc::now();
        
        // 自动保存
        let _ = self.save_leaderboard().await;
    }
    
    pub async fn get_leaderboard(&self, limit: usize) -> Vec<LeaderboardEntry> {
        let leaderboard = self.leaderboard.read().await;
        let mut entries: Vec<LeaderboardEntry> = leaderboard.values().cloned().collect();
        
        // 按分数排序
        entries.sort_by(|a, b| b.score.cmp(&a.score));
        
        // 添加排名
        for (i, entry) in entries.iter_mut().enumerate() {
            let mut entry_clone = entry.clone();
            entry_clone.player_id = entry.player_id.clone();
            entry_clone.rank = i + 1;
            *entry = entry_clone;
        }
        
        entries.into_iter().take(limit).collect()
    }
    
    pub async fn create_session(
        &self,
        player_id: String,
        player_name: String,
        room_id: Option<String>,
        reconnect_token: String,
        is_spectator: bool,
        chips: u32,
    ) {
        let mut sessions = self.player_sessions.write().await;
        
        sessions.insert(player_id.clone(), PlayerSession {
            player_id: player_id.clone(),
            player_name,
            room_id,
            reconnect_token,
            last_active: Utc::now(),
            is_spectator,
            chips,
            game_state: None,
        });
        
        // 自动保存
        let _ = self.save_sessions().await;
    }
    
    pub async fn update_session(
        &self,
        player_id: &str,
        room_id: Option<String>,
        game_state: Option<GameStateSnapshot>,
    ) -> bool {
        let mut sessions = self.player_sessions.write().await;
        
        if let Some(session) = sessions.get_mut(player_id) {
            session.room_id = room_id;
            session.game_state = game_state;
            session.last_active = Utc::now();
            
            // 自动保存
            let _ = self.save_sessions().await;
            true
        } else {
            false
        }
    }
    
    pub async fn get_session(&self, player_id: &str) -> Option<PlayerSession> {
        let sessions = self.player_sessions.read().await;
        sessions.get(player_id).cloned()
    }
    
    pub async fn validate_reconnect_token(
        &self,
        player_id: &str,
        token: &str,
    ) -> bool {
        let sessions = self.player_sessions.read().await;
        sessions.get(player_id)
            .map(|session| session.reconnect_token == token)
            .unwrap_or(false)
    }
    
    pub async fn remove_session(&self, player_id: &str) {
        let mut sessions = self.player_sessions.write().await;
        sessions.remove(player_id);
        
        // 自动保存
        let _ = self.save_sessions().await;
    }
    
    pub async fn cleanup_old_sessions(&self, max_age_minutes: i64) {
        let now = Utc::now();
        let mut sessions = self.player_sessions.write().await;
        
        sessions.retain(|_, session| {
            let age = now - session.last_active;
            age.num_minutes() < max_age_minutes
        });
        
        // 自动保存
        let _ = self.save_sessions().await;
    }
    
    pub async fn get_player_stats(&self, player_id: &str) -> Option<PlayerStats> {
        let leaderboard = self.leaderboard.read().await;
        leaderboard.get(player_id).map(|entry| {
            let win_rate = if entry.games_played > 0 {
                entry.games_won as f64 / entry.games_played as f64 * 100.0
            } else {
                0.0
            };
            
            PlayerStats {
                id: entry.player_id.clone(),
                name: entry.player_name.clone(),
                total_games: entry.games_played,
                total_wins: entry.games_won,
                win_rate,
                total_profit: entry.score,
                rank: 0, // 需要在调用时计算
            }
        })
    }
}