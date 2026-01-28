use crate::game::card::{Card, Rank};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandType {
    HighCard,          // 高牌
    Pair,              // 一对
    Flush,             // 同花
    Straight,          // 顺子
    ThreeOfAKind,      // 三条
    StraightFlush,     // 同花顺
}

impl HandType {
    pub fn to_string(&self) -> String {
        match self {
            HandType::HighCard => "高牌",
            HandType::Pair => "一对",
            HandType::Flush => "同花",
            HandType::Straight => "顺子",
            HandType::ThreeOfAKind => "三条",
            HandType::StraightFlush => "同花顺",
        }.to_string()
    }
}

pub struct HandEvaluator;

impl HandEvaluator {
    // 评估手牌类型和权重
    pub fn evaluate(cards: &[Card]) -> (HandType, u32) {
        let mut sorted_cards = cards.to_vec();
        sorted_cards.sort_by(|a, b| b.rank.cmp(&a.rank));

        // 检查是否同花
        let is_flush = Self::is_flush(&sorted_cards);

        // 检查是否顺子
        let (is_straight, straight_high) = Self::is_straight(&sorted_cards);

        // 检查对子和三条
        let rank_counts = Self::count_ranks(&sorted_cards);
        let mut pairs = 0;
        let mut three_of_a_kind = false;
        let mut high_rank = 0;

        for (rank, count) in rank_counts {
            let rank_value = rank as u32;
            if rank_value > high_rank {
                high_rank = rank_value;
            }

            match count {
                2 => pairs += 1,
                3 => three_of_a_kind = true,
                _ => (),
            }
        }

        // 判断手牌类型
        if is_flush && is_straight {
            // 同花顺
            (HandType::StraightFlush, straight_high)
        } else if three_of_a_kind {
            // 三条
            (HandType::ThreeOfAKind, high_rank)
        } else if is_straight {
            // 顺子
            (HandType::Straight, straight_high)
        } else if is_flush {
            // 同花
            (HandType::Flush, high_rank)
        } else if pairs > 0 {
            // 一对
            (HandType::Pair, high_rank)
        } else {
            // 高牌
            (HandType::HighCard, high_rank)
        }
    }

    fn is_flush(cards: &[Card]) -> bool {
        if cards.len() < 3 {
            return false;
        }

        let first_suit = cards[0].suit;
        cards.iter().all(|card| card.suit == first_suit)
    }

    fn is_straight(cards: &[Card]) -> (bool, u32) {
        if cards.len() < 3 {
            return (false, 0);
        }

        let mut values: Vec<u32> = cards.iter()
            .map(|c| c.rank as u32)
            .collect();
        values.sort();
        values.dedup();

        if values.len() < 3 {
            return (false, 0);
        }

        // 检查普通顺子
        for i in 0..=values.len() - 3 {
            if values[i] + 1 == values[i+1] && values[i+1] + 1 == values[i+2] {
                return (true, values[i+2]);
            }
        }

        // 检查A-2-3的特殊情况
        if values.contains(&14) && values.contains(&2) && values.contains(&3) {
            return (true, 3);
        }

        (false, 0)
    }

    fn count_ranks(cards: &[Card]) -> HashMap<Rank, u32> {
        let mut counts = HashMap::new();
        for card in cards {
            *counts.entry(card.rank).or_insert(0) += 1;
        }
        counts
    }
}