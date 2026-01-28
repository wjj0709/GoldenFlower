use serde::{Deserialize, Serialize};

// 玩家动作
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PlayerAction {
    Bet(u32),      // 下注
    Raise(u32),    // 加注
    Call,          // 跟注
    Check,         // 过牌
    Fold,          // 弃牌
    AllIn,         // 全下
}

// 游戏状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum GameState {
    Waiting,       // 等待玩家加入
    Ready,         // 准备开始
    Dealing,       // 发牌
    PreFlop,       // 第一轮下注
    Flop,          // 第二轮下注
    Turn,          // 第三轮下注
    River,         // 第四轮下注
    Showdown,      // 摊牌
    Finished,      // 游戏结束
}

// 客户端到服务器的消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Join { name: String },
    Leave,
    Action(PlayerAction),
    Chat(String),
    Ready,
}

// 服务器到客户端的消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome { player_id: u32, players: Vec<PlayerInfo> },
    PlayerJoined(PlayerInfo),
    PlayerLeft(u32),
    GameStateChanged(GameState),
    DealCards { cards: Vec<String>, pot: u32 },
    PlayerAction { player_id: u32, action: PlayerAction, pot: u32 },
    Turn { player_id: u32, min_bet: u32, time_limit: u8 },
    Showdown { results: Vec<PlayerResult> },
    Winner { player_id: u32, amount: u32 },
    Error(String),
    Chat { player_id: u32, message: String },
}

// 玩家信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub id: u32,
    pub name: String,
    pub chips: u32,
    pub is_ready: bool,
    pub is_active: bool,
}

// 游戏结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerResult {
    pub player_id: u32,
    pub cards: Vec<String>,
    pub hand_type: String,
    pub rank: u32,
}