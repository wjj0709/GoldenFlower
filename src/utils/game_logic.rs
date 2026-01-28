//! 游戏逻辑模块
//! 包含牌型判断、比较等核心游戏逻辑

use crate::models::card::{Card, PokerHand};
use std::cmp::Ordering;

/// 判断三张牌的牌型
pub fn evaluate_hand(cards: &[Card; 3]) -> PokerHand {
    let mut ranks: Vec<u8> = cards.iter().map(|c| c.rank.value()).collect();
    ranks.sort();

    let is_flush = cards[0].suit == cards[1].suit && cards[1].suit == cards[2].suit;
    let is_straight = {
        // 处理A-2-3的特殊顺子
        if ranks == [2, 3, 14] {
            true
        } else {
            ranks[0] + 1 == ranks[1] && ranks[1] + 1 == ranks[2]
        }
    };

    // 检查豹子（三条）
    if ranks[0] == ranks[1] && ranks[1] == ranks[2] {
        return PokerHand::ThreeOfAKind;
    }

    // 检查同花顺
    if is_flush && is_straight {
        return PokerHand::StraightFlush;
    }

    // 检查同花
    if is_flush {
        return PokerHand::Flush;
    }

    // 检查顺子
    if is_straight {
        return PokerHand::Straight;
    }

    // 检查对子
    if ranks[0] == ranks[1] || ranks[1] == ranks[2] {
        return PokerHand::Pair;
    }

    // 高牌
    PokerHand::HighCard
}

/// 比较两手牌的大小
/// 返回：Ordering::Greater 表示hand1大于hand2
pub fn compare_hands(hand1: &[Card; 3], hand2: &[Card; 3]) -> Ordering {
    let hand1_type = evaluate_hand(hand1);
    let hand2_type = evaluate_hand(hand2);

    // 先比较牌型
    match hand1_type.value().cmp(&hand2_type.value()) {
        Ordering::Greater => return Ordering::Greater,
        Ordering::Less => return Ordering::Less,
        Ordering::Equal => {
            // 牌型相同，比较牌的点数
            compare_same_hand_type(hand1, hand2, &hand1_type)
        }
    }
}

/// 比较相同牌型的两手牌
fn compare_same_hand_type(hand1: &[Card; 3], hand2: &[Card; 3], hand_type: &PokerHand) -> Ordering {
    let mut ranks1: Vec<u8> = hand1.iter().map(|c| c.rank.value()).collect();
    let mut ranks2: Vec<u8> = hand2.iter().map(|c| c.rank.value()).collect();
    
    ranks1.sort_unstable_by(|a, b| b.cmp(a)); // 降序排序
    ranks2.sort_unstable_by(|a, b| b.cmp(a));

    match hand_type {
        PokerHand::ThreeOfAKind => {
            // 豹子比较三条的点数
            ranks1[0].cmp(&ranks2[0])
        }
        PokerHand::StraightFlush | PokerHand::Straight => {
            // 顺子和同花顺比较最大牌
            // 处理A-2-3的特殊情况
            if ranks1 == [14, 3, 2] {
                ranks1 = vec![3, 2, 1];
            }
            if ranks2 == [14, 3, 2] {
                ranks2 = vec![3, 2, 1];
            }
            ranks1[0].cmp(&ranks2[0])
        }
        PokerHand::Flush | PokerHand::HighCard => {
            // 同花和高牌比较所有牌的点数
            compare_card_by_card(&ranks1, &ranks2)
        }
        PokerHand::Pair => {
            // 对子先比较对子点数，再比较单牌
            let pair1 = find_pair_rank(&ranks1);
            let pair2 = find_pair_rank(&ranks2);
            
            match pair1.cmp(&pair2) {
                Ordering::Equal => {
                    // 对子点数相同，比较单牌
                    let single1 = get_single_card(&ranks1);
                    let single2 = get_single_card(&ranks2);
                    single1.cmp(&single2)
                }
                other => other,
            }
        }
    }
}

/// 逐张比较牌的点数
fn compare_card_by_card(ranks1: &[u8], ranks2: &[u8]) -> Ordering {
    for (r1, r2) in ranks1.iter().zip(ranks2.iter()) {
        match r1.cmp(r2) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// 在对子牌型中找到对子的点数
fn find_pair_rank(ranks: &[u8]) -> u8 {
    if ranks[0] == ranks[1] {
        ranks[0]
    } else {
        ranks[1]
    }
}

/// 获取对子牌型中的单牌点数
fn get_single_card(ranks: &[u8]) -> u8 {
    if ranks[0] == ranks[1] {
        ranks[2]
    } else {
        ranks[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::card::{Suit, Rank};

    #[test]
    fn test_evaluate_hand() {
        // 测试豹子
        let three_of_a_kind = [
            Card::new(Suit::Spade, Rank::Ace),
            Card::new(Suit::Heart, Rank::Ace),
            Card::new(Suit::Club, Rank::Ace),
        ];
        assert_eq!(evaluate_hand(&three_of_a_kind), PokerHand::ThreeOfAKind);

        // 测试同花顺
        let straight_flush = [
            Card::new(Suit::Spade, Rank::Ten),
            Card::new(Suit::Spade, Rank::Jack),
            Card::new(Suit::Spade, Rank::Queen),
        ];
        assert_eq!(evaluate_hand(&straight_flush), PokerHand::StraightFlush);
    }
}