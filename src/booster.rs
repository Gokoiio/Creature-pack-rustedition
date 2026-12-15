use crate::economy::claim_pack_mission;
use crate::{BoosterPack, Card, CardDatabase, GameSave, PackRecord, Rarity};
use rand::Rng;

pub const CARDS_PER_PACK: usize = 5;
pub const RARITY_WEIGHTS: [(Rarity, f64); 7] = [
    (Rarity::Common, 55.0),
    (Rarity::Uncommon, 25.0),
    (Rarity::Rare, 12.0),
    (Rarity::Epic, 5.0),
    (Rarity::Legendary, 2.0),
    (Rarity::Mythical, 0.8),
    (Rarity::SecretRare, 0.2),
];

pub fn open_pack<R: Rng + ?Sized>(
    database: &CardDatabase,
    pack: &BoosterPack,
    save: &mut GameSave,
    rng: &mut R,
    day: i64,
) -> Result<Vec<Card>, String> {
    let Some(pack) = database
        .packs
        .iter()
        .find(|available| available.id == pack.id)
    else {
        return Err("That booster pack is not available.".into());
    };
    if save.coins < u64::from(pack.price) {
        return Err("Not enough coins. Collect your free daily reward.".into());
    }
    let pool = database
        .cards
        .iter()
        .filter(|card| card.set_id == pack.set_id)
        .collect::<Vec<_>>();
    if pool.is_empty() {
        return Err("This pack has no cards configured.".into());
    }
    if RARITY_WEIGHTS
        .iter()
        .any(|(rarity, _)| !pool.iter().any(|card| card.rarity == *rarity))
    {
        return Err("This pack is missing cards for one or more rarity tiers.".into());
    }

    let mut pulled = Vec::with_capacity(CARDS_PER_PACK);
    for _ in 0..CARDS_PER_PACK {
        let rarity = roll_rarity(rng);
        let matching = pool
            .iter()
            .filter(|card| card.rarity == rarity)
            .collect::<Vec<_>>();
        pulled.push((**matching[rng.gen_range(0..matching.len())]).clone());
    }
    save.coins -= u64::from(pack.price);
    claim_pack_mission(save, day);
    save.opened_packs += 1;
    save.add_cards(&pulled);
    save.history.push(PackRecord {
        pack_name: pack.name.clone(),
        cards: pulled.iter().map(|card| card.id.clone()).collect(),
        opened_at_day: day,
    });
    if save.history.len() > 50 {
        save.history.remove(0);
    }
    save.update_achievements();
    Ok(pulled)
}

fn roll_rarity<R: Rng + ?Sized>(rng: &mut R) -> Rarity {
    let mut roll = rng.gen_range(0.0..100.0);
    for (rarity, weight) in RARITY_WEIGHTS {
        if roll < weight {
            return rarity;
        }
        roll -= weight;
    }
    Rarity::Common
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::starter_database;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn odds_are_configurable_and_sum_to_one_hundred() {
        assert!(
            (RARITY_WEIGHTS.iter().map(|(_, weight)| weight).sum::<f64>() - 100.0).abs()
                < f64::EPSILON
        );
        let mut rng = StdRng::seed_from_u64(7);
        let mut counts = [0usize; 7];
        for _ in 0..100_000 {
            let rarity = roll_rarity(&mut rng);
            counts[Rarity::ALL
                .iter()
                .position(|candidate| *candidate == rarity)
                .unwrap()] += 1;
        }
        assert!((counts[0] as f64 / 100_000.0 - 0.55).abs() < 0.01);
        assert!(counts[6] > 100 && counts[6] < 300);
    }

    #[test]
    fn opening_pack_generates_five_cards_and_keeps_duplicates() {
        let db = starter_database().unwrap();
        let mut save = GameSave::default();
        let pack = &db.packs[0];
        let mut rng = StdRng::seed_from_u64(3);
        let cards = open_pack(&db, pack, &mut save, &mut rng, 20).unwrap();
        assert_eq!(cards.len(), 5);
        assert_eq!(save.coins, 450);
        assert_eq!(save.total_cards, 5);
        assert_eq!(save.opened_packs, 1);
        assert_eq!(save.history[0].cards.len(), 5);
        assert_eq!(save.owned.values().sum::<u32>(), 5);
    }

    #[test]
    fn insufficient_funds_do_not_mutate_progress() {
        let db = starter_database().unwrap();
        let mut save = GameSave {
            coins: 99,
            ..GameSave::default()
        };
        let before = save.clone();
        let mut rng = StdRng::seed_from_u64(4);
        assert!(open_pack(&db, &db.packs[0], &mut save, &mut rng, 1).is_err());
        assert_eq!(save, before);
    }
}
