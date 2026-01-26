// src/models.rs
use serde::{Deserialize, Serialize};
use std::fmt;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Suit {
    Spade,    // 黑桃
    Heart,    // 红桃
    Diamond,  // 方块
    Club,     // 梅花
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Suit::Spade => write!(f, "♠"),
            Suit::Heart => write!(f, "♥"),
            Suit::Diamond => write!(f, "♦"),
            Suit::Club => write!(f, "♣"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Rank {
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,   // J
    Queen = 12,  // Q
    King = 13,   // K
    Ace = 14,    // A
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Rank::Two => write!(f, "2"),
            Rank::Three => write!(f, "3"),
            Rank::Four => write!(f, "4"),
            Rank::Five => write!(f, "5"),
            Rank::Six => write!(f, "6"),
            Rank::Seven => write!(f, "7"),
            Rank::Eight => write!(f, "8"),
            Rank::Nine => write!(f, "9"),
            Rank::Ten => write!(f, "10"),
            Rank::Jack => write!(f, "J"),
            Rank::Queen => write!(f, "Q"),
            Rank::King => write!(f, "K"),
            Rank::Ace => write!(f, "A"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", self.rank, self.suit)
    }
}

impl PartialOrd for Card {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Card {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.rank as u8, self.suit as u8).cmp(&(other.rank as u8, other.suit as u8))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandType {
    HighCard,          // 散牌
    Pair,              // 对子
    Straight,          // 顺子
    Flush,             // 同花
    StraightFlush,     // 同花顺
    ThreeOfAKind,      // 豹子
}

impl fmt::Display for HandType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            HandType::HighCard => write!(f, "散牌"),
            HandType::Pair => write!(f, "对子"),
            HandType::Straight => write!(f, "顺子"),
            HandType::Flush => write!(f, "同花"),
            HandType::StraightFlush => write!(f, "同花顺"),
            HandType::ThreeOfAKind => write!(f, "豹子"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub hand_type: HandType,
    pub score: u32,
}

impl Hand {
    pub fn new(mut cards: Vec<Card>) -> Self {
        cards.sort();
        let hand_type = Self::evaluate_hand(&cards);
        let score = Self::calculate_score(&cards, &hand_type);
        
        Self {
            cards,
            hand_type,
            score,
        }
    }
    
    fn evaluate_hand(cards: &[Card]) -> HandType {
        if cards.len() != 3 {
            return HandType::HighCard;
        }
        
        // 检查是否为豹子
        if cards[0].rank == cards[1].rank && cards[1].rank == cards[2].rank {
            return HandType::ThreeOfAKind;
        }
        
        // 检查是否为同花
        let is_flush = cards[0].suit == cards[1].suit && cards[1].suit == cards[2].suit;
        
        // 检查是否为顺子
        let mut ranks: Vec<u8> = cards.iter().map(|c| c.rank as u8).collect();
        ranks.sort();
        
        let is_straight = (ranks[0] + 1 == ranks[1] && ranks[1] + 1 == ranks[2])
            || (ranks[0] == 2 && ranks[1] == 3 && ranks[2] == 14); // A,2,3
        
        if is_flush && is_straight {
            return HandType::StraightFlush;
        }
        if is_flush {
            return HandType::Flush;
        }
        if is_straight {
            return HandType::Straight;
        }
        
        // 检查是否为对子
        if cards[0].rank == cards[1].rank 
            || cards[0].rank == cards[2].rank 
            || cards[1].rank == cards[2].rank {
            return HandType::Pair;
        }
        
        HandType::HighCard
    }
    
    fn calculate_score(cards: &[Card], hand_type: &HandType) -> u32 {
        let mut score = match hand_type {
            HandType::ThreeOfAKind => 6_000_000,
            HandType::StraightFlush => 5_000_000,
            HandType::Flush => 4_000_000,
            HandType::Straight => 3_000_000,
            HandType::Pair => 2_000_000,
            HandType::HighCard => 1_000_000,
        };
        
        let mut ranks: Vec<u8> = cards.iter().map(|c| c.rank as u8).collect();
        ranks.sort_by(|a, b| b.cmp(a)); // 降序排列
        
        match hand_type {
            HandType::ThreeOfAKind => {
                score += (ranks[0] as u32) * 10000;
            },
            HandType::Pair => {
                let pair_rank = if ranks[0] == ranks[1] {
                    ranks[0]
                } else if ranks[1] == ranks[2] {
                    ranks[1]
                } else {
                    ranks[0]
                };
                
                score += (pair_rank as u32) * 10000;
                // 加上单牌的值
                let kickers: Vec<u8> = ranks.into_iter().filter(|&r| r != pair_rank).collect();
                score += (kickers[0] as u32) * 100;
            },
            _ => {
                // 对于其他牌型，按牌面大小计算
                score += (ranks[0] as u32) * 10000;
                score += (ranks[1] as u32) * 100;
                score += ranks[2] as u32;
            }
        }
        
        score
    }
}

impl PartialOrd for Hand {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Hand {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.score.cmp(&other.score)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub hand: Option<Hand>,
    pub chips: u32,
    pub is_folded: bool,
    pub is_all_in: bool,
    pub current_bet: u32,
    pub total_games: u32,
    pub total_wins: u32,
    pub total_profit: i64,
    pub is_spectator: bool,
    pub reconnect_token: Option<String>,
    pub last_seen: Option<DateTime<Utc>>,
}

impl Player {
    pub fn new(id: String, name: String, is_spectator: bool) -> Self {
        Self {
            id,
            name,
            hand: None,
            chips: if is_spectator { 0 } else { 1000 },
            is_folded: false,
            is_all_in: false,
            current_bet: 0,
            total_games: 0,
            total_wins: 0,
            total_profit: 0,
            is_spectator,
            reconnect_token: None,
            last_seen: Some(Utc::now()),
        }
    }
    
    pub fn update_stats(&mut self, is_winner: bool, profit: i64) {
        self.total_games += 1;
        if is_winner {
            self.total_wins += 1;
        }
        self.total_profit += profit;
    }
    
    pub fn get_win_rate(&self) -> f64 {
        if self.total_games == 0 {
            return 0.0;
        }
        self.total_wins as f64 / self.total_games as f64 * 100.0
    }
    
    pub fn generate_reconnect_token(&mut self) -> String {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let token: String = (0..16)
            .map(|_| rng.sample(rand::distributions::Alphanumeric) as char)
            .collect();
        self.reconnect_token = Some(token.clone());
        token
    }
    
    pub fn update_last_seen(&mut self) {
        self.last_seen = Some(Utc::now());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub config: GameConfig,
    pub players: Vec<Player>,
    pub spectators: Vec<Player>,
    pub is_private: bool,
    pub password: Option<String>,
    pub created_at: DateTime<Utc>,
    pub max_players: usize,
}

impl Room {
    pub fn new(id: String, name: String, config: GameConfig, is_private: bool, password: Option<String>) -> Self {
        Self {
            id,
            name,
            config,
            players: Vec::new(),
            spectators: Vec::new(),
            is_private,
            password,
            created_at: Utc::now(),
            max_players: config.max_players,
        }
    }
    
    pub fn can_join_as_player(&self) -> bool {
        self.players.len() < self.max_players
    }
    
    pub fn can_join_as_spectator(&self) -> bool {
        true // 观战人数不限
    }
    
    pub fn add_player(&mut self, mut player: Player) -> bool {
        if self.can_join_as_player() && !player.is_spectator {
            player.update_last_seen();
            self.players.push(player);
            true
        } else {
            false
        }
    }
    
    pub fn add_spectator(&mut self, mut player: Player) -> bool {
        if self.can_join_as_spectator() && player.is_spectator {
            player.update_last_seen();
            self.spectators.push(player);
            true
        } else {
            false
        }
    }
    
    pub fn remove_player(&mut self, player_id: &str) -> Option<Player> {
        if let Some(pos) = self.players.iter().position(|p| p.id == player_id) {
            Some(self.players.remove(pos))
        } else if let Some(pos) = self.spectators.iter().position(|p| p.id == player_id) {
            Some(self.spectators.remove(pos))
        } else {
            None
        }
    }
    
    pub fn get_player(&mut self, player_id: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == player_id)
            .or_else(|| self.spectators.iter_mut().find(|p| p.id == player_id))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GameMessage {
    // 基础消息
    Welcome { 
        player_id: String, 
        player_name: String,
        reconnect_token: Option<String>,
    },
    PlayerJoined { 
        player_id: String, 
        player_name: String,
        is_spectator: bool,
    },
    PlayerLeft { 
        player_id: String,
        reason: String,
    },
    PlayerReconnected {
        player_id: String,
        player_name: String,
    },
    DealCards { 
        cards: Vec<Card>,
        player_id: String,
    },
    BetRoundStart { 
        current_player: String, 
        min_bet: u32 
    },
    BetAction { 
        player_id: String, 
        action: BetAction 
    },
    GameResult { 
        winner_id: String, 
        pot: u32, 
        hand: Hand,
        profit: i64,
    },
    GameState { 
        players: Vec<Player>, 
        pot: u32, 
        current_bet: u32,
        spectators_count: usize,
    },
    ChatMessage { 
        from: String, 
        message: String,
        is_spectator: bool,
    },
    Error { 
        message: String,
        code: ErrorCode,
    },
    
    // 房间系统消息
    RoomList { 
        rooms: Vec<RoomInfo>,
    },
    RoomCreated { 
        room: RoomInfo,
    },
    RoomJoined { 
        room: RoomInfo,
        player_type: PlayerType,
    },
    RoomLeft { 
        room_id: String,
    },
    RoomInfoUpdate { 
        room: RoomInfo,
    },
    
    // 排行榜消息
    Leaderboard { 
        players: Vec<PlayerStats>,
        refresh_time: DateTime<Utc>,
    },
    
    // 观战消息
    SpectatorJoined {
        spectator_id: String,
        spectator_name: String,
    },
    SpectatorLeft {
        spectator_id: String,
    },
    SpectatorData {
        game_state: GameStateSnapshot,
    },
    
    // 断线重连
    ReconnectRequest {
        player_id: String,
        token: String,
    },
    ReconnectSuccess {
        player: Player,
        room: RoomInfo,
        game_state: Option<GameStateSnapshot>,
    },
    ReconnectFailed {
        reason: String,
    },
    
    // 系统命令
    Command {
        command: ClientCommand,
        args: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientCommand {
    CreateRoom,
    JoinRoom,
    LeaveRoom,
    ListRooms,
    ListPlayers,
    Leaderboard,
    Spectate,
    Play,
    Reconnect,
    Help,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlayerType {
    Player,
    Spectator,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: String,
    pub name: String,
    pub player_count: usize,
    pub spectator_count: usize,
    pub max_players: usize,
    pub is_private: bool,
    pub is_playing: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStats {
    pub id: String,
    pub name: String,
    pub total_games: u32,
    pub total_wins: u32,
    pub win_rate: f64,
    pub total_profit: i64,
    pub rank: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStateSnapshot {
    pub players: Vec<Player>,
    pub pot: u32,
    pub current_bet: u32,
    pub dealer_index: usize,
    pub current_player_index: usize,
    pub round_phase: RoundPhase,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RoundPhase {
    Waiting,
    Dealing,
    Betting,
    Showdown,
    Finished,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BetAction {
    Fold,
    Call,
    Raise(u32),
    Check,
    AllIn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ErrorCode {
    RoomFull,
    RoomNotFound,
    InvalidPassword,
    InvalidToken,
    PlayerNotFound,
    GameInProgress,
    InvalidCommand,
    PermissionDenied,
    ConnectionLost,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameConfig {
    pub min_players: usize,
    pub max_players: usize,
    pub small_blind: u32,
    pub big_blind: u32,
    pub allow_spectators: bool,
    pub enable_reconnect: bool,
    pub initial_chips: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub player_id: String,
    pub player_name: String,
    pub score: i64,
    pub games_played: u32,
    pub games_won: u32,
    pub chips: u32,
    pub last_updated: DateTime<Utc>,
}