use crate::{BoosterPack, Card, CardDatabase, CardSet, Rarity};

const CREATURES: &str = include_str!("../assets/creatures.csv");

pub fn starter_database() -> Result<CardDatabase, String> {
    let sets = vec![
        CardSet {
            id: "meadow".into(),
            name: "Whispering Meadow".into(),
            subtitle: "Where little wonders take root".into(),
            color: [120, 194, 139],
        },
        CardSet {
            id: "tidepool".into(),
            name: "Moonlit Tidepool".into(),
            subtitle: "Secrets beneath the silver waves".into(),
            color: [79, 156, 196],
        },
        CardSet {
            id: "starlight".into(),
            name: "Starlight Hollow".into(),
            subtitle: "Dreams glow in the dark".into(),
            color: [149, 116, 196],
        },
    ];
    let packs = vec![
        BoosterPack {
            id: "meadow_pack".into(),
            name: "Meadow Whispers".into(),
            set_id: "meadow".into(),
            price: 100,
            color: [106, 180, 118],
        },
        BoosterPack {
            id: "tidepool_pack".into(),
            name: "Tidepool Treasures".into(),
            set_id: "tidepool".into(),
            price: 100,
            color: [67, 144, 190],
        },
        BoosterPack {
            id: "starlight_pack".into(),
            name: "Starlight Dreams".into(),
            set_id: "starlight".into(),
            price: 100,
            color: [134, 101, 184],
        },
    ];
    let creatures = CREATURES
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>();
    if creatures.len() < 100 {
        return Err(format!(
            "Starter content needs at least 100 creatures, found {}",
            creatures.len()
        ));
    }
    let mut cards = Vec::with_capacity(creatures.len() * sets.len());
    for (number, line) in creatures.iter().enumerate() {
        let fields = line.split('|').collect::<Vec<_>>();
        if fields.len() != 5 || fields.iter().any(|field| field.trim().is_empty()) {
            return Err(format!("Invalid creature record at line {}", number + 2));
        }
        let rarity = rarity_for_index(number, creatures.len());
        for (set_index, set) in sets.iter().enumerate() {
            let description = format!(
                "{} is a {} {} creature: {}.",
                fields[1], fields[3], fields[2], fields[4]
            );
            cards.push(Card {
                id: format!("{}-{}", set.id, fields[0]),
                creature_name: fields[1].into(),
                rarity,
                description,
                number: number as u32 + 1,
                element: fields[2].into(),
                set_id: set.id.clone(),
                temperament: fields[3].into(),
                appearance: format!("{} · {set_index} ", fields[4]),
            });
        }
    }
    if cards
        .iter()
        .any(|card| card.creature_name.len() > 48 || card.id.len() > 64)
    {
        return Err("Card data exceeds supported field length".into());
    }
    Ok(CardDatabase { cards, sets, packs })
}

fn rarity_for_index(index: usize, total: usize) -> Rarity {
    let rank = index as f64 / total as f64;
    if rank < 0.55 {
        Rarity::Common
    } else if rank < 0.80 {
        Rarity::Uncommon
    } else if rank < 0.93 {
        Rarity::Rare
    } else if rank < 0.97 {
        Rarity::Epic
    } else if rank < 0.98 {
        Rarity::Legendary
    } else if rank < 0.99 {
        Rarity::Mythical
    } else if index + 1 == total {
        Rarity::SecretRare
    } else {
        Rarity::Mythical
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_content_is_valid_and_has_every_rarity() {
        let db = starter_database().unwrap();
        assert_eq!(db.sets.len(), 3);
        assert_eq!(db.packs.len(), 3);
        assert!(db.cards.len() >= 300);
        for rarity in Rarity::ALL {
            assert!(
                db.cards.iter().any(|card| card.rarity == rarity),
                "missing {rarity:?}"
            );
        }
        let mut ids = db.cards.iter().map(|card| &card.id).collect::<Vec<_>>();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), db.cards.len());
    }
}
