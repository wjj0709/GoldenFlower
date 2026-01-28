use crate::game::card::Card;

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub chips: u32,
    pub hand: Vec<Card>,
    pub bet_amount: u32,
    pub is_active: bool,
    pub is_ready: bool,
    pub has_folded: bool,
    pub is_all_in: bool,
}

impl Player {
    pub fn new(id: u32, name: String, starting_chips: u32) -> Self {
        Player {
            id,
            name,
            chips: starting_chips,
            hand: Vec::new(),
            bet_amount: 0,
            is_active: true,
            is_ready: false,
            has_folded: false,
            is_all_in: false,
        }
    }

    pub fn reset_for_new_round(&mut self) {
        self.hand.clear();
        self.bet_amount = 0;
        self.has_folded = false;
        self.is_all_in = false;
    }

    pub fn receive_cards(&mut self, cards: Vec<Card>) {
        self.hand = cards;
    }

    pub fn make_bet(&mut self, amount: u32) -> Result<u32, String> {
        if amount > self.chips {
            return Err("筹码不足".to_string());
        }

        self.chips -= amount;
        self.bet_amount += amount;

        if self.chips == 0 {
            self.is_all_in = true;
        }

        Ok(amount)
    }

    pub fn can_afford(&self, amount: u32) -> bool {
        self.chips >= amount
    }

    pub fn get_hand_strings(&self) -> Vec<String> {
        self.hand.iter().map(|c| c.to_string()).collect()
    }
}