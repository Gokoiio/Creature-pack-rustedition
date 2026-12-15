pub mod booster;
pub mod collection;
pub mod content;
pub mod economy;
pub mod save;
pub mod ui;

#[cfg(target_os = "android")]
#[macroquad::main("Creature Pack")]
pub async fn main() {
    ui::run().await;
}

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythical,
    SecretRare,
}

impl Rarity {
    pub const ALL: [Rarity; 7] = [
        Self::Common,
        Self::Uncommon,
        Self::Rare,
        Self::Epic,
        Self::Legendary,
        Self::Mythical,
        Self::SecretRare,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Legendary => "Legendary",
            Self::Mythical => "Mythical",
            Self::SecretRare => "Secret Rare",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub id: String,
    pub creature_name: String,
    pub rarity: Rarity,
    pub description: String,
    pub number: u32,
    pub element: String,
    pub set_id: String,
    pub temperament: String,
    pub appearance: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CardSet {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BoosterPack {
    pub id: String,
    pub name: String,
    pub set_id: String,
    pub price: u32,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CardDatabase {
    pub cards: Vec<Card>,
    pub sets: Vec<CardSet>,
    pub packs: Vec<BoosterPack>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PackRecord {
    pub pack_name: String,
    pub cards: Vec<String>,
    pub opened_at_day: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GameSave {
    pub schema_version: u32,
    pub player_name: String,
    pub coins: u64,
    pub owned: BTreeMap<String, u32>,
    pub last_daily_day: Option<i64>,
    pub last_mission_day: Option<i64>,
    pub pack_missions_claimed: u32,
    pub opened_packs: u32,
    pub total_cards: u64,
    pub history: Vec<PackRecord>,
    pub achievements: BTreeSet<String>,
    pub starter_pack_claimed: bool,
}

impl Default for GameSave {
    fn default() -> Self {
        Self {
            schema_version: 1,
            player_name: "Little Collector".to_owned(),
            coins: 500,
            owned: BTreeMap::new(),
            last_daily_day: None,
            last_mission_day: None,
            pack_missions_claimed: 0,
            opened_packs: 0,
            total_cards: 0,
            history: Vec::new(),
            achievements: BTreeSet::new(),
            starter_pack_claimed: false,
        }
    }
}

impl GameSave {
    pub fn add_cards(&mut self, cards: &[Card]) {
        for card in cards {
            *self.owned.entry(card.id.clone()).or_default() += 1;
            self.total_cards += 1;
        }
        self.update_achievements();
    }

    pub fn update_achievements(&mut self) {
        if self.total_cards >= 1 {
            self.achievements.insert("first_find".into());
        }
        if self.opened_packs >= 10 {
            self.achievements.insert("pack_explorer".into());
        }
        if self.owned.values().sum::<u32>() >= 100 {
            self.achievements.insert("hundred_cards".into());
        }
    }
}
