//! 扑克牌相关模型
//! 定义牌的花色、点数、牌型等

use serde::{Serialize, Deserialize};
use std::fmt;

/// 扑克牌花色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Suit {
    /// 黑桃 ♠
    Spade,
    /// 红心 ♥
    Heart,
    /// 梅花 ♣
    Club,
    /// 方块 ♦
    Diamond,
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Suit::Spade => write!(f, "♠"),
            Suit::Heart => write!(f, "♥"),
            Suit::Club => write!(f, "♣"),
            Suit::Diamond => write!(f, "♦"),
        }
    }
}

/// 扑克牌点数
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rank {
    /// 2
    Two,
    /// 3
    Three,
    /// 4
    Four,
    /// 5
    Five,
    /// 6
    Six,
    /// 7
    Seven,
    /// 8
    Eight,
    /// 9
    Nine,
    /// 10
    Ten,
    /// 杰克 (J)
    Jack,
    /// 皇后 (Q)
    Queen,
    /// 国王 (K)
    King,
    /// 王牌 (A)
    Ace,
}

impl Rank {
    /// 获取点数对应的数值（用于比较大小）
    pub fn value(&self) -> u8 {
        match self {
            Rank::Two => 2,
            Rank::Three => 3,
            Rank::Four => 4,
            Rank::Five => 5,
            Rank::Six => 6,
            Rank::Seven => 7,
            Rank::Eight => 8,
            Rank::Nine => 9,
            Rank::Ten => 10,
            Rank::Jack => 11,
            Rank::Queen => 12,
            Rank::King => 13,
            Rank::Ace => 14,
        }
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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

/// 单张扑克牌
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Card {
    /// 花色
    pub suit: Suit,
    /// 点数
    pub rank: Rank,
}

impl Card {
    /// 创建一张新牌
    pub fn new(suit: Suit, rank: Rank) -> Self {
        Self { suit, rank }
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank, self.suit)
    }
}

/// 炸金花牌型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokerHand {
    /// 散牌（高牌）
    HighCard,
    /// 对子
    Pair,
    /// 顺子
    Straight,
    /// 同花
    Flush,
    /// 同花顺
    StraightFlush,
    /// 豹子（三条）
    ThreeOfAKind,
}

impl PokerHand {
    /// 获取牌型对应的权重值（用于比较大小）
    pub fn value(&self) -> u8 {
        match self {
            PokerHand::HighCard => 1,
            PokerHand::Pair => 2,
            PokerHand::Straight => 3,
            PokerHand::Flush => 4,
            PokerHand::StraightFlush => 5,
            PokerHand::ThreeOfAKind => 6,
        }
    }
}

impl fmt::Display for PokerHand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PokerHand::HighCard => write!(f, "高牌"),
            PokerHand::Pair => write!(f, "对子"),
            PokerHand::Straight => write!(f, "顺子"),
            PokerHand::Flush => write!(f, "同花"),
            PokerHand::StraightFlush => write!(f, "同花顺"),
            PokerHand::ThreeOfAKind => write!(f, "豹子"),
        }
    }
}