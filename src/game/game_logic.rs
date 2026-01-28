use super::card::Deck;
use super::hand::{HandEvaluator, HandType};
use super::player::Player;
use crate::protocol::messages::{GameState, PlayerAction, PlayerResult};
use std::collections::HashMap;

pub struct GameLogic {
    pub players: HashMap<u32, Player>,
    pub deck: Deck,
    pub pot: u32,
    pub current_player: Option<u32>,
    pub game_state: GameState,
    pub player_order: Vec<u32>,
    pub current_bet: u32,
    pub starting_chips: u32,
    pub small_blind: u32,
    pub big_blind: u32,
    pub dealer_position: usize,
}

impl GameLogic {
    pub fn new(starting_chips: u32) -> Self {
        GameLogic {
            players: HashMap::new(),
            deck: Deck::new(),
            pot: 0,
            current_player: None,
            game_state: GameState::Waiting,
            player_order: Vec::new(),
            current_bet: 0,
            starting_chips,
            small_blind: 10,
            big_blind: 20,
            dealer_position: 0,
        }
    }

    pub fn add_player(&mut self, id: u32, name: String) -> Result<(), String> {
        if self.players.len() >= 17 {
            return Err("已达到最大玩家数(17人)".to_string());
        }

        if self.game_state != GameState::Waiting {
            return Err("游戏已开始，无法加入".to_string());
        }

        let player = Player::new(id, name, self.starting_chips);
        self.players.insert(id, player);
        self.player_order.push(id);

        Ok(())
    }

    pub fn remove_player(&mut self, player_id: u32) {
        self.players.remove(&player_id);
        self.player_order.retain(|&id| id != player_id);
    }

    pub fn start_game(&mut self) -> Result<(), String> {
        if self.players.len() < 2 {
            return Err("至少需要2名玩家才能开始游戏".to_string());
        }

        if self.players.len() > 17 {
            return Err("最多支持17名玩家".to_string());
        }

        // 重置所有玩家状态
        for player in self.players.values_mut() {
            player.reset_for_new_round();
        }

        // 洗牌
        self.deck = Deck::new();
        self.deck.shuffle();

        self.pot = 0;
        self.current_bet = 0;
        self.game_state = GameState::Dealing;

        // 发牌
        for player in self.players.values_mut() {
            if let Some(cards) = self.deck.deal(3) {
                player.receive_cards(cards);
            }
        }

        // 设置小盲注和大盲注
        if self.player_order.len() >= 2 {
            let small_blind_id = self.player_order[self.dealer_position];
            let big_blind_id = self.player_order[(self.dealer_position + 1) % self.player_order.len()];

            if let Some(player) = self.players.get_mut(&small_blind_id) {
                player.make_bet(self.small_blind).unwrap();
                self.pot += self.small_blind;
            }

            if let Some(player) = self.players.get_mut(&big_blind_id) {
                player.make_bet(self.big_blind).unwrap();
                self.pot += self.big_blind;
                self.current_bet = self.big_blind;
            }
        }

        // 设置当前玩家
        let next_player_pos = (self.dealer_position + 2) % self.player_order.len();
        self.current_player = Some(self.player_order[next_player_pos]);

        self.game_state = GameState::PreFlop;

        Ok(())
    }

    pub fn process_action(&mut self, player_id: u32, action: PlayerAction) -> Result<(), String> {
        if self.current_player != Some(player_id) {
            return Err("不是当前玩家的回合".to_string());
        }

        let player = self.players.get_mut(&player_id).ok_or("玩家不存在")?;

        match action {
            PlayerAction::Bet(amount) => {
                if amount <= self.current_bet {
                    return Err("下注金额必须大于当前注额".to_string());
                }
                let bet_amount = player.make_bet(amount)?;
                self.pot += bet_amount;
                self.current_bet = bet_amount;
            }
            PlayerAction::Call => {
                let call_amount = self.current_bet.saturating_sub(player.bet_amount);
                let bet_amount = player.make_bet(call_amount)?;
                self.pot += bet_amount;
            }
            PlayerAction::Check => {
                if player.bet_amount < self.current_bet {
                    return Err("不能过牌，必须跟注或加注".to_string());
                }
            }
            PlayerAction::Fold => {
                player.has_folded = true;
                player.is_active = false;
            }
            PlayerAction::Raise(amount) => {
                if amount <= self.current_bet {
                    return Err("加注金额必须大于当前注额".to_string());
                }
                let raise_amount = amount - player.bet_amount;
                let bet_amount = player.make_bet(raise_amount)?;
                self.pot += bet_amount;
                self.current_bet = amount;
            }
            PlayerAction::AllIn => {
                let all_in_amount = player.chips;
                let bet_amount = player.make_bet(all_in_amount)?;
                self.pot += bet_amount;
                if player.bet_amount > self.current_bet {
                    self.current_bet = player.bet_amount;
                }
            }
        }

        // 移动到下一个玩家
        self.next_player();

        // 检查回合是否结束
        if self.check_round_complete() {
            self.next_round();
        }

        Ok(())
    }

    fn next_player(&mut self) {
        let current_pos = self.player_order
            .iter()
            .position(|&id| Some(id) == self.current_player)
            .unwrap_or(0);

        for i in 1..=self.player_order.len() {
            let next_pos = (current_pos + i) % self.player_order.len();
            let next_id = self.player_order[next_pos];

            if let Some(player) = self.players.get(&next_id) {
                if player.is_active && !player.has_folded && !player.is_all_in {
                    self.current_player = Some(next_id);
                    return;
                }
            }
        }

        self.current_player = None;
    }

    fn check_round_complete(&self) -> bool {
        if self.current_player.is_none() {
            return true;
        }

        let active_players: Vec<&Player> = self.players.values()
            .filter(|p| p.is_active && !p.has_folded)
            .collect();

        if active_players.len() <= 1 {
            return true;
        }

        // 检查所有活跃玩家是否都已下注相同的金额或全下
        let mut same_bet = true;
        let mut first_bet = None;

        for player in active_players {
            if !player.is_all_in {
                if let Some(bet) = first_bet {
                    if player.bet_amount != bet {
                        same_bet = false;
                        break;
                    }
                } else {
                    first_bet = Some(player.bet_amount);
                }
            }
        }

        same_bet
    }

    fn next_round(&mut self) {
        match self.game_state {
            GameState::PreFlop => {
                self.game_state = GameState::Flop;
                self.reset_bets();
            }
            GameState::Flop => {
                self.game_state = GameState::Turn;
                self.reset_bets();
            }
            GameState::Turn => {
                self.game_state = GameState::River;
                self.reset_bets();
            }
            GameState::River => {
                self.game_state = GameState::Showdown;
                self.determine_winner();
            }
            _ => {}
        }
    }

    fn reset_bets(&mut self) {
        self.current_bet = 0;
        for player in self.players.values_mut() {
            player.bet_amount = 0;
        }

        // 重置当前玩家为第一个活跃玩家
        if let Some(&first_id) = self.player_order.first() {
            self.current_player = Some(first_id);
        }
    }

    fn determine_winner(&mut self) {
        let mut active_players: Vec<(u32, &Player)> = self.players.iter()
            .filter(|(_, p)| p.is_active && !p.has_folded)
            .map(|(id, p)| (*id, p))
            .collect();

        if active_players.is_empty() {
            return;
        }

        // 如果只有一个活跃玩家，他获胜
        if active_players.len() == 1 {
            let (winner_id, _) = active_players[0];
            if let Some(player) = self.players.get_mut(&winner_id) {
                player.chips += self.pot;
            }
            self.pot = 0;
            self.game_state = GameState::Finished;
            return;
        }

        // 比较牌型
        let mut player_results: Vec<(u32, HandType, u32)> = active_players.iter()
            .map(|(id, player)| {
                let (hand_type, rank) = HandEvaluator::evaluate(&player.hand);
                (*id, hand_type, rank)
            })
            .collect();

        // 按牌型排序（从大到小）
        player_results.sort_by(|a, b| {
            b.1.cmp(&a.1)  // 先比较牌型
                .then_with(|| b.2.cmp(&a.2))  // 再比较点数
        });

        // 分配筹码
        if let Some((winner_id, _, _)) = player_results.first() {
            if let Some(player) = self.players.get_mut(winner_id) {
                player.chips += self.pot;
            }
        }

        self.pot = 0;
        self.game_state = GameState::Finished;
    }

    pub fn get_active_players(&self) -> Vec<u32> {
        self.players.iter()
            .filter(|(_, p)| p.is_active && !p.has_folded)
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn get_player_results(&self) -> Vec<PlayerResult> {
        let mut results = Vec::new();

        for (id, player) in &self.players {
            if player.is_active && !player.has_folded {
                let (hand_type, rank) = HandEvaluator::evaluate(&player.hand);
                results.push(PlayerResult {
                    player_id: *id,
                    cards: player.get_hand_strings(),
                    hand_type: hand_type.to_string(),
                    rank,
                });
            }
        }

        results.sort_by(|a, b| b.rank.cmp(&a.rank));
        results
    }
}