use crate::{Card, CardDatabase, GameSave, Rarity};

pub fn owned_quantity(save: &GameSave, card_id: &str) -> u32 {
    save.owned.get(card_id).copied().unwrap_or(0)
}

pub fn set_progress(database: &CardDatabase, save: &GameSave, set_id: &str) -> (usize, usize) {
    let cards = database.cards.iter().filter(|card| card.set_id == set_id);
    let total = cards.clone().count();
    let owned = cards
        .filter(|card| owned_quantity(save, &card.id) > 0)
        .count();
    (owned, total)
}

pub fn filtered_cards<'a>(
    database: &'a CardDatabase,
    save: &GameSave,
    set_id: Option<&str>,
    rarity: Option<Rarity>,
    query: &str,
    show_missing: bool,
) -> Vec<&'a Card> {
    let query = query.trim().to_lowercase();
    let mut cards = database
        .cards
        .iter()
        .filter(|card| {
            set_id.map(|set| card.set_id == set).unwrap_or(true)
                && rarity
                    .map(|selected| card.rarity == selected)
                    .unwrap_or(true)
                && (query.is_empty()
                    || card.creature_name.to_lowercase().contains(&query)
                    || card.element.to_lowercase().contains(&query))
                && (show_missing || owned_quantity(save, &card.id) > 0)
        })
        .collect::<Vec<_>>();
    cards.sort_by_key(|card| (card.set_id.clone(), card.number));
    cards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::starter_database;

    #[test]
    fn duplicates_increase_quantity_but_not_set_completion() {
        let db = starter_database().unwrap();
        let mut save = GameSave::default();
        let card = db
            .cards
            .iter()
            .find(|card| card.set_id == "meadow")
            .unwrap();
        save.add_cards(&[card.clone(), card.clone(), card.clone()]);
        assert_eq!(owned_quantity(&save, &card.id), 3);
        assert_eq!(set_progress(&db, &save, "meadow"), (1, 100));
    }

    #[test]
    fn filters_support_name_rarity_and_missing_cards() {
        let db = starter_database().unwrap();
        let mut save = GameSave::default();
        let card = db
            .cards
            .iter()
            .find(|card| card.creature_name == "Mosswink" && card.set_id == "meadow")
            .unwrap();
        save.owned.insert(card.id.clone(), 1);
        assert_eq!(
            filtered_cards(
                &db,
                &save,
                Some("meadow"),
                Some(Rarity::Common),
                "moss",
                false
            )
            .len(),
            1
        );
        assert_eq!(
            filtered_cards(&db, &save, Some("meadow"), None, "", false).len(),
            1
        );
        assert_eq!(
            filtered_cards(&db, &save, Some("meadow"), None, "", true).len(),
            100
        );
    }
}
