//! 玩家模型
//! 定义玩家状态、动作等

use serde::{Serialize, Deserialize};
use uuid::Uuid;
use crate::models::card::Card;

/// 玩家状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerStatus {
    /// 等待中（未准备）
    Waiting,
    /// 准备就绪
    Ready,
    /// 游戏中
    Playing,
    /// 已看牌
    LookedCards,
    /// 已弃牌
    Folded,
    /// 全下
    AllIn,
    /// 已淘汰
    Eliminated,
}

/// 玩家动作
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerAction {
    /// 跟注（匹配当前注额）
    Call,
    /// 加注（必须大于当前注额）
    Raise(u32),
    /// 过牌（当前注额为0时可用）
    Check,
    /// 弃牌
    Fold,
    /// 全下（押上所有筹码）
    AllIn,
    /// 看牌
    LookCards,
}

/// 玩家信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    /// 玩家唯一ID
    pub id: Uuid,
    /// 玩家名称
    pub name: String,
    /// 玩家当前状态
    pub status: PlayerStatus,
    /// 玩家筹码数量
    pub chips: u32,
    /// 玩家当前下注额
    pub current_bet: u32,
    /// 玩家手牌（初始为空）
    pub cards: Option<[Card; 3]>,
    /// 是否已看牌
    pub has_looked: bool,
    /// 玩家座位号
    pub seat_number: usize,
    /// 是否为庄家
    pub is_dealer: bool,
    /// 是否为当前行动玩家
    pub is_current_player: bool,
    /// WebSocket连接ID
    pub connection_id: Option<String>,
}

impl Player {
    /// 创建新玩家
    pub fn new(name: String, seat_number: usize) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            status: PlayerStatus::Waiting,
            chips: 1000, // 初始筹码
            current_bet: 0,
            cards: None,
            has_looked: false,
            seat_number,
            is_dealer: false,
            is_current_player: false,
            connection_id: None,
        }
    }

    /// 重置玩家回合状态
    pub fn reset_round(&mut self) {
        self.current_bet = 0;
        if matches!(self.status, PlayerStatus::Playing | PlayerStatus::LookedCards) {
            self.status = PlayerStatus::Playing;
        }
        self.has_looked = false;
        self.cards = None;
    }

    /// 玩家下注
    pub fn bet(&mut self, amount: u32) -> Result<(), String> {
        if amount > self.chips {
            return Err("筹码不足".to_string());
        }
        
        self.chips -= amount;
        self.current_bet += amount;
        Ok(())
    }

    /// 玩家看牌
    pub fn look_cards(&mut self) {
        self.has_looked = true;
        self.status = PlayerStatus::LookedCards;
    }

    /// 玩家弃牌
    pub fn fold(&mut self) {
        self.status = PlayerStatus::Folded;
    }

    /// 玩家全下
    pub fn go_all_in(&mut self) -> Result<u32, String> {
        let all_in_amount = self.chips;
        self.bet(all_in_amount)?;
        self.status = PlayerStatus::AllIn;
        Ok(all_in_amount)
    }

    /// 检查玩家是否仍处于游戏中（未弃牌/淘汰）
    pub fn is_active(&self) -> bool {
        !matches!(self.status, PlayerStatus::Folded | PlayerStatus::Eliminated)
    }
}