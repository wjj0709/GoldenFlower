//! 游戏模型
//! 定义游戏状态、游戏房间等

use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use uuid::Uuid;
use crate::models::player::{Player, PlayerAction, PlayerStatus};
use crate::models::card::{Card, Suit, Rank};
use rand::seq::SliceRandom;
use rand::thread_rng;
use std::sync::Arc;
use tokio::sync::RwLock;

/// 游戏状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameState {
    /// 等待玩家加入
    WaitingForPlayers,
    /// 进行中
    InProgress,
    /// 下注回合
    BettingRound,
    /// 摊牌阶段
    Showdown,
    /// 游戏结束
    Finished,
}

/// 游戏状态（简化版，用于API返回）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStatus {
    /// 游戏ID
    pub game_id: String,
    /// 当前游戏状态
    pub state: GameState,
    /// 玩家数量
    pub player_count: usize,
    /// 当前注额
    pub current_bet: u32,
    /// 底池总额
    pub pot: u32,
    /// 庄家座位号
    pub dealer_seat: usize,
    /// 当前行动玩家座位号
    pub current_player_seat: usize,
    /// 存活玩家数量
    pub active_players: usize,
}

/// 下注回合
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BettingRound {
    /// 第一轮下注（发牌后）
    First,
    /// 第二轮下注
    Second,
    /// 第三轮下注
    Third,
}

/// 游戏房间
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    /// 游戏唯一ID
    pub id: String,
    /// 游戏状态
    pub state: GameState,
    /// 玩家列表
    pub players: Vec<Player>,
    /// 当前下注额
    pub current_bet: u32,
    /// 底池总额
    pub pot: u32,
    /// 庄家索引
    pub dealer_index: usize,
    /// 当前行动玩家索引
    pub current_player_index: usize,
    /// 下注回合
    pub betting_round: BettingRound,
    /// 牌堆
    pub deck: Vec<Card>,
    /// 最小加注额
    pub min_raise: u32,
    /// 最大玩家数
    pub max_players: usize,
    /// 游戏创建者
    pub creator_id: Uuid,
}

impl Game {
    /// 创建新游戏
    pub fn new(creator_id: Uuid, max_players: usize) -> Self {
        let mut players = Vec::with_capacity(max_players);
        let player = Player::new("创建者".to_string(), 0);
        players.push(player);

        Self {
            id: Self::generate_room_id(),
            state: GameState::WaitingForPlayers,
            players,
            current_bet: 0,
            pot: 0,
            dealer_index: 0,
            current_player_index: 0,
            betting_round: BettingRound::First,
            deck: Self::create_deck(),
            min_raise: 10, // 最小加注额为10
            max_players,
            creator_id,
        }
    }

    /// 生成房间ID（6位字母数字）
    fn generate_room_id() -> String {
        use rand::Rng;
        const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let mut rng = rand::thread_rng();
        
        (0..6)
            .map(|_| {
                let idx = rng.gen_range(0..CHARSET.len());
                CHARSET[idx] as char
            })
            .collect()
    }

    /// 创建一副完整的扑克牌
    fn create_deck() -> Vec<Card> {
        let mut deck = Vec::with_capacity(52);
        
        let suits = [Suit::Spade, Suit::Heart, Suit::Club, Suit::Diamond];
        let ranks = [
            Rank::Two, Rank::Three, Rank::Four, Rank::Five,
            Rank::Six, Rank::Seven, Rank::Eight, Rank::Nine,
            Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace,
        ];

        for &suit in &suits {
            for &rank in &ranks {
                deck.push(Card::new(suit, rank));
            }
        }

        deck
    }

    /// 洗牌
    pub fn shuffle_deck(&mut self) {
        let mut rng = thread_rng();
        self.deck.shuffle(&mut rng);
    }

    /// 加入玩家
    pub fn join_player(&mut self, name: String) -> Result<Player, String> {
        if self.state != GameState::WaitingForPlayers {
            return Err("游戏已开始，无法加入".to_string());
        }

        if self.players.len() >= self.max_players {
            return Err("房间已满".to_string());
        }

        let seat_number = self.players.len();
        let player = Player::new(name, seat_number);

        self.players.push(player.clone());

        Ok(player)
    }

    /// 开始游戏
    pub fn start_game(&mut self) -> Result<(), String> {
        if self.state != GameState::WaitingForPlayers {
            return Err("游戏已开始".to_string());
        }

        if self.players.len() < 2 {
            return Err("至少需要2名玩家".to_string());
        }

        // 设置所有玩家状态为准备
        for player in &mut self.players {
            player.status = PlayerStatus::Playing;
        }

        // 洗牌
        self.shuffle_deck();

        // 设置庄家（随机选择）
        self.dealer_index = rand::random::<usize>() % self.players.len();
        self.players[self.dealer_index].is_dealer = true;

        // 当前行动玩家为庄家下一位
        self.current_player_index = (self.dealer_index + 1) % self.players.len();
        self.players[self.current_player_index].is_current_player = true;

        // 发牌
        self.deal_cards();

        // 更新游戏状态
        self.state = GameState::BettingRound;
        self.betting_round = BettingRound::First;

        Ok(())
    }

    /// 发牌给所有玩家
    fn deal_cards(&mut self) {
        for i in 0..self.players.len() {
            if let Some(cards) = self.draw_three_cards() {
                self.players[i].cards = Some(cards);
            }
        }
    }

    /// 从牌堆抽取三张牌
    fn draw_three_cards(&mut self) -> Option<[Card; 3]> {
        if self.deck.len() < 3 {
            return None;
        }

        let cards = [
            self.deck.remove(0),
            self.deck.remove(0),
            self.deck.remove(0),
        ];

        Some(cards)
    }

    /// 执行玩家动作
    pub fn process_player_action(
        &mut self, 
        player_id: Uuid, 
        action: PlayerAction
    ) -> Result<(), String> {
        let player_index = self.find_player_index(player_id)
            .ok_or("玩家不存在".to_string())?;

        // 验证是否是当前玩家的回合
        if player_index != self.current_player_index {
            return Err("不是你的回合".to_string());
        }

        // 处理玩家动作
        match action {
            PlayerAction::Check => self.handle_check(player_index)?,
            PlayerAction::Call => self.handle_call(player_index)?,
            PlayerAction::Raise(amount) => self.handle_raise(player_index, amount)?,
            PlayerAction::Fold => self.handle_fold(player_index),
            PlayerAction::AllIn => self.handle_all_in(player_index)?,
            PlayerAction::LookCards => self.handle_look_cards(player_index),
        }

        // 移动到下一个玩家
        self.move_to_next_player();

        // 检查回合是否结束
        if self.is_betting_round_complete() {
            self.next_betting_round();
        }

        Ok(())
    }

    /// 处理过牌
    fn handle_check(&mut self, _player_index: usize) -> Result<(), String> {
        if self.current_bet > 0 {
            return Err("当前有注额，不能过牌".to_string());
        }

        Ok(())
    }

    /// 处理跟注
    fn handle_call(&mut self, player_index: usize) -> Result<(), String> {
        let player = &mut self.players[player_index];
        let call_amount = self.current_bet.saturating_sub(player.current_bet);
        
        if call_amount > 0 {
            player.bet(call_amount)?;
            self.pot += call_amount;
        }

        Ok(())
    }

    /// 处理加注
    fn handle_raise(&mut self, player_index: usize, amount: u32) -> Result<(), String> {
        let player = &mut self.players[player_index];
        
        // 验证加注额是否有效
        let total_needed = self.current_bet.saturating_sub(player.current_bet) + amount;
        if amount < self.min_raise {
            return Err(format!("加注额必须至少为{}", self.min_raise));
        }
        if total_needed > self.current_bet + amount {
            return Err("加注额不足".to_string());
        }

        player.bet(total_needed)?;
        self.current_bet = player.current_bet;
        self.pot += total_needed;
        self.min_raise = amount; // 更新最小加注额

        Ok(())
    }

    /// 处理弃牌
    fn handle_fold(&mut self, player_index: usize) {
        self.players[player_index].fold();
    }

    /// 处理全下
    fn handle_all_in(&mut self, player_index: usize) -> Result<(), String> {
        let player = &mut self.players[player_index];
        let all_in_amount = player.go_all_in()?;
        
        self.pot += all_in_amount;
        
        // 如果全下金额大于当前注额，更新当前注额
        if player.current_bet > self.current_bet {
            self.current_bet = player.current_bet;
        }

        Ok(())
    }

    /// 处理看牌
    fn handle_look_cards(&mut self, player_index: usize) {
        self.players[player_index].look_cards();
    }

    /// 移动到下一个存活玩家
    fn move_to_next_player(&mut self) {
        // 清除当前玩家标记
        if let Some(player) = self.players.get_mut(self.current_player_index) {
            player.is_current_player = false;
        }

        let start_index = self.current_player_index;
        let mut next_index = (start_index + 1) % self.players.len();
        
        // 寻找下一个存活的玩家
        while next_index != start_index {
            if self.players[next_index].is_active() {
                self.current_player_index = next_index;
                self.players[next_index].is_current_player = true;
                return;
            }
            next_index = (next_index + 1) % self.players.len();
        }

        // 如果没有找到其他存活玩家，保持当前玩家
        if let Some(player) = self.players.get_mut(start_index) {
            player.is_current_player = true;
            self.current_player_index = start_index;
        }
    }

    /// 检查当前下注回合是否完成
    fn is_betting_round_complete(&self) -> bool {
        // 检查是否所有存活玩家都已行动且下注额一致
        let active_players: Vec<&Player> = self.players.iter()
            .filter(|p| p.is_active())
            .collect();

        if active_players.len() <= 1 {
            return true;
        }

        let first_bet = active_players[0].current_bet;
        active_players.iter().all(|p| p.current_bet == first_bet)
    }

    /// 进入下一轮下注
    fn next_betting_round(&mut self) {
        match self.betting_round {
            BettingRound::First => {
                self.betting_round = BettingRound::Second;
                self.reset_player_bets();
            }
            BettingRound::Second => {
                self.betting_round = BettingRound::Third;
                self.reset_player_bets();
            }
            BettingRound::Third => {
                self.state = GameState::Showdown;
                self.determine_winner();
            }
        }
    }

    /// 重置玩家下注额（保留累计下注额）
    fn reset_player_bets(&mut self) {
        for player in &mut self.players {
            player.current_bet = 0;
        }
        self.current_bet = 0;
    }

    /// 根据玩家ID查找玩家索引
    fn find_player_index(&self, player_id: Uuid) -> Option<usize> {
        self.players.iter().position(|p| p.id == player_id)
    }

    /// 确定胜者
    fn determine_winner(&mut self) {
        // 实现牌型比较逻辑
        // 这里简化处理：选择第一个未弃牌的玩家为胜者
        if let Some(winner) = self.players.iter_mut()
            .find(|p| p.is_active()) {
            winner.chips += self.pot;
            self.pot = 0;
        }
        
        self.state = GameState::Finished;
    }

    /// 获取游戏状态（简化版）
    pub fn get_status(&self) -> GameStatus {
        let active_players = self.players.iter()
            .filter(|p| p.is_active())
            .count();

        GameStatus {
            game_id: self.id.clone(),
            state: self.state.clone(),
            player_count: self.players.len(),
            current_bet: self.current_bet,
            pot: self.pot,
            dealer_seat: self.dealer_index,
            current_player_seat: self.current_player_index,
            active_players,
        }
    }
}

/// 游戏管理器（用于全局游戏状态管理）
pub type SharedGameManager = Arc<RwLock<GameManager>>;

#[derive(Debug)]
pub struct GameManager {
    /// 活跃的游戏房间
    pub games: HashMap<String, Arc<RwLock<Game>>>,
}

impl GameManager {
    /// 创建新的游戏管理器
    pub fn new() -> Self {
        Self {
            games: HashMap::new(),
        }
    }

    /// 创建新游戏
    pub fn create_game(&mut self, creator_id: Uuid, max_players: usize) -> String {
        let game = Game::new(creator_id, max_players);
        let game_id = game.id.clone();
        self.games.insert(game_id.clone(), Arc::new(RwLock::new(game)));
        game_id
    }

    /// 获取游戏
    pub fn get_game(&self, game_id: &str) -> Option<Arc<RwLock<Game>>> {
        self.games.get(game_id).cloned()
    }

    /// 移除游戏
    pub fn remove_game(&mut self, game_id: &str) {
        self.games.remove(game_id);
    }
}