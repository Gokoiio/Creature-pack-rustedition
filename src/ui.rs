use crate::{
    booster::open_pack,
    collection::{filtered_cards, owned_quantity, set_progress},
    content::starter_database,
    economy::{claim_daily_reward, current_day, DAILY_REWARD},
    save::{backup_path, load, load_or_default, save_path, store},
    Card, CardDatabase, GameSave, Rarity,
};
use ::rand::{rngs::StdRng, SeedableRng};
#[cfg(target_os = "android")]
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;

const W: f32 = 390.0;
const H: f32 = 844.0;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Home,
    Packs,
    Collection,
    Shop,
    Profile,
}

pub async fn run() {
    let database = match starter_database() {
        Ok(database) => database,
        Err(error) => loop {
            clear_background(Color::from_rgba(27, 24, 40, 255));
            draw_text(
                "Creature Pack could not load its card library.",
                24.0,
                100.0,
                24.0,
                WHITE,
            );
            draw_text(&error, 24.0, 140.0, 18.0, RED);
            next_frame().await;
        },
    };
    #[cfg(target_os = "android")]
    let (sound, sound_error) = match load_sound_from_bytes(&tone_wave(610.0, 0.22)).await {
        Ok(sound) => (Some(sound), None),
        Err(error) => (None, Some(format!("Audio could not start: {error}"))),
    };
    #[cfg(not(target_os = "android"))]
    let sound_error: Option<String> = None;
    let path = save_path();
    let (save, save_blocked, mut notice) = match load_or_default(&path) {
        Ok(save) => (save, false, String::new()),
        Err(error) => (
            GameSave::default(),
            true,
            format!("Save not loaded: {error}. Restore a backup or start fresh in Profile."),
        ),
    };
    if notice.is_empty() {
        notice = sound_error.unwrap_or_default();
    }
    let mut app = App {
        database,
        save,
        screen: Screen::Home,
        save_blocked,
        selected_pack: 0,
        selected_set: 0,
        selected_rarity: None,
        show_missing: false,
        collection_page: 0,
        detail_card: None,
        search: String::new(),
        search_active: false,
        pull: None,
        reveal_index: 0,
        pull_summary: false,
        #[cfg(target_os = "android")]
        sound,
        show_history: false,
        history_page: 0,
        notice: std::mem::take(&mut notice),
        notice_until: 0.0,
        rng: StdRng::from_entropy(),
    };
    if !app.save_blocked {
        if !app.save.starter_pack_claimed {
            app.save.starter_pack_claimed = true;
            let cards = starter_cards(&app.database);
            app.save.add_cards(&cards);
        }
        app.persist();
    }

    loop {
        let scale = (screen_width() / W).min(screen_height() / H);
        let origin = vec2(
            (screen_width() - W * scale) * 0.5,
            (screen_height() - H * scale) * 0.5,
        );
        let mouse = {
            let (x, y) = mouse_position();
            (vec2(x, y) - origin) / scale
        };
        let clicked = is_mouse_button_pressed(MouseButton::Left)
            && mouse.x >= 0.0
            && mouse.x <= W
            && mouse.y >= 0.0
            && mouse.y <= H;
        let delta = get_frame_time();
        let time = get_time() as f32;
        app.handle_text_input();
        app.update(mouse, clicked, time);

        clear_background(Color::from_rgba(24, 25, 43, 255));
        let camera = Camera2D {
            target: vec2(W * 0.5, H * 0.5),
            zoom: vec2(2.0 * scale / screen_width(), -2.0 * scale / screen_height()),
            offset: vec2(screen_width() * 0.5, screen_height() * 0.5),
            ..Default::default()
        };
        set_camera(&camera);
        draw_background(time);
        app.draw(time, delta);
        set_default_camera();
        next_frame().await;
    }
}

struct App {
    database: CardDatabase,
    save: GameSave,
    screen: Screen,
    save_blocked: bool,
    selected_pack: usize,
    selected_set: usize,
    selected_rarity: Option<Rarity>,
    show_missing: bool,
    collection_page: usize,
    detail_card: Option<String>,
    search: String,
    search_active: bool,
    pull: Option<Vec<Card>>,
    reveal_index: usize,
    pull_summary: bool,
    #[cfg(target_os = "android")]
    sound: Option<Sound>,
    show_history: bool,
    history_page: usize,
    notice: String,
    notice_until: f32,
    rng: StdRng,
}

impl App {
    fn persist(&mut self) {
        if self.save_blocked {
            return;
        }
        if let Err(error) = store(&save_path(), &self.save) {
            self.toast(format!("Save failed: {error}"));
        }
    }

    fn toast(&mut self, message: String) {
        self.notice = message;
        self.notice_until = get_time() as f32 + 3.5;
    }

    fn update(&mut self, mouse: Vec2, clicked: bool, time: f32) {
        if clicked && (779.0..=H).contains(&mouse.y) {
            self.screen = match mouse.x {
                x if x < 78.0 => Screen::Home,
                x if x < 156.0 => Screen::Packs,
                x if x < 234.0 => Screen::Collection,
                x if x < 312.0 => Screen::Shop,
                _ => Screen::Profile,
            };
            self.pull = None;
        }
        match self.screen {
            Screen::Home => self.update_home(mouse, clicked),
            Screen::Packs => self.update_packs(mouse, clicked),
            Screen::Collection => self.update_collection(mouse, clicked),
            Screen::Shop => self.update_shop(mouse, clicked),
            Screen::Profile => self.update_profile(mouse, clicked),
        }
        if !self.notice.is_empty() && time > self.notice_until {
            self.notice.clear();
        }
    }

    fn update_home(&mut self, mouse: Vec2, clicked: bool) {
        if clicked && inside(mouse, 20.0, 566.0, 350.0, 56.0) {
            self.claim_daily();
        }
        if clicked && inside(mouse, 20.0, 650.0, 350.0, 78.0) {
            self.screen = Screen::Packs;
        }
    }

    fn update_packs(&mut self, mouse: Vec2, clicked: bool) {
        if let Some(cards) = &self.pull {
            if clicked && inside(mouse, 25.0, 690.0, 340.0, 62.0) {
                if self.pull_summary {
                    self.pull = None;
                    self.pull_summary = false;
                } else if self.reveal_index + 1 < cards.len() {
                    self.reveal_index += 1;
                    self.play_reveal();
                } else {
                    self.pull_summary = true;
                }
            }
            return;
        }
        if clicked && inside(mouse, 20.0, 201.0, 350.0, 270.0) {
            let row = ((mouse.y - 201.0) / 93.0).floor() as usize;
            self.selected_pack = row.min(self.database.packs.len().saturating_sub(1));
        }
        if clicked && inside(mouse, 22.0, 628.0, 346.0, 64.0) {
            if !self.save.starter_pack_claimed {
                self.save.starter_pack_claimed = true;
                self.save.add_cards(&starter_cards(&self.database));
            }
            let pack = self.database.packs[self.selected_pack].clone();
            match open_pack(
                &self.database,
                &pack,
                &mut self.save,
                &mut self.rng,
                current_day(),
            ) {
                Ok(cards) => {
                    self.pull = Some(cards);
                    self.reveal_index = 0;
                    self.pull_summary = false;
                    self.play_reveal();
                    self.persist();
                }
                Err(error) => self.toast(error),
            }
        }
    }

    fn update_collection(&mut self, mouse: Vec2, clicked: bool) {
        if self.detail_card.is_some() {
            if clicked && inside(mouse, 22.0, 692.0, 346.0, 52.0) {
                self.detail_card = None;
            }
            return;
        }
        if self.search_active {
            if is_key_pressed(KeyCode::Enter) {
                self.search_active = false;
            }
            if is_key_pressed(KeyCode::Escape) {
                self.search_active = false;
            }
        }
        if !clicked {
            return;
        }
        if inside(mouse, 22.0, 194.0, 346.0, 42.0) {
            self.search_active = true;
            return;
        }
        if inside(mouse, 22.0, 244.0, 170.0, 36.0) {
            self.selected_set = (self.selected_set + 1) % (self.database.sets.len() + 1);
            self.collection_page = 0;
        } else if inside(mouse, 198.0, 244.0, 170.0, 36.0) {
            self.selected_rarity = match self.selected_rarity {
                None => Some(Rarity::Common),
                Some(rarity) => match Rarity::ALL
                    .iter()
                    .position(|candidate| *candidate == rarity)
                {
                    Some(index) if index + 1 < Rarity::ALL.len() => Some(Rarity::ALL[index + 1]),
                    _ => None,
                },
            };
            self.collection_page = 0;
        } else if inside(mouse, 22.0, 289.0, 346.0, 36.0) {
            self.show_missing = !self.show_missing;
            self.collection_page = 0;
        } else if inside(mouse, 22.0, 744.0, 346.0, 32.0) {
            let set = self.current_set_filter();
            let count = filtered_cards(
                &self.database,
                &self.save,
                set,
                self.selected_rarity,
                &self.search,
                self.show_missing,
            )
            .len();
            let pages = count.div_ceil(7).max(1);
            if mouse.x < 130.0 {
                self.collection_page = self.collection_page.saturating_sub(1);
            } else if mouse.x > 260.0 {
                self.collection_page = (self.collection_page + 1).min(pages - 1);
            }
        } else if inside(mouse, 22.0, 334.0, 346.0, 407.0) {
            let index = self.collection_page * 7 + ((mouse.y - 334.0) / 59.0).floor() as usize;
            let set = self.current_set_filter();
            let cards = filtered_cards(
                &self.database,
                &self.save,
                set,
                self.selected_rarity,
                &self.search,
                self.show_missing,
            );
            if let Some(card) = cards.get(index) {
                self.detail_card = Some(card.id.clone());
            }
        }
    }

    fn current_set_filter(&self) -> Option<&str> {
        if self.selected_set == 0 {
            None
        } else {
            self.database
                .sets
                .get(self.selected_set - 1)
                .map(|set| set.id.as_str())
        }
    }

    fn update_shop(&mut self, mouse: Vec2, clicked: bool) {
        if clicked
            && (inside(mouse, 22.0, 202.0, 346.0, 79.0) || inside(mouse, 22.0, 506.0, 346.0, 52.0))
        {
            self.claim_daily();
        }
        if clicked && inside(mouse, 22.0, 298.0, 346.0, 77.0) {
            let newly = !self.save.achievements.contains("first_discovery_coins");
            if newly && !self.save.owned.is_empty() {
                self.save.coins += 100;
                self.save
                    .achievements
                    .insert("first_discovery_coins".into());
                self.persist();
                self.toast("Collection discovery bonus: +100 coins!".into());
            } else if newly {
                self.toast("Find a card first to unlock the +100 coin mission.".into());
            } else {
                self.toast("Collection discovery bonus already claimed.".into());
            }
        }
        if clicked && inside(mouse, 22.0, 384.0, 346.0, 77.0) {
            let newly = !self.save.achievements.contains("set_starter");
            let collected = self.save.owned.len() as u64;
            if newly && collected >= 25 {
                self.save.coins += 250;
                self.save.achievements.insert("set_starter".into());
                self.persist();
                self.toast("25-card collection milestone: +250 coins!".into());
            } else if newly {
                self.toast(format!(
                    "Collect 25 different cards to unlock ({collected}/25)."
                ));
            } else {
                self.toast("Collection milestone already claimed.".into());
            }
        }
    }

    fn update_profile(&mut self, mouse: Vec2, clicked: bool) {
        if !clicked {
            return;
        }
        if self.show_history {
            if inside(mouse, 22.0, 690.0, 346.0, 52.0) {
                self.show_history = false;
            } else if inside(mouse, 22.0, 640.0, 346.0, 38.0) {
                let pages = self.save.history.len().div_ceil(6).max(1);
                if mouse.x < 130.0 {
                    self.history_page = self.history_page.saturating_sub(1);
                } else if mouse.x > 260.0 {
                    self.history_page = (self.history_page + 1).min(pages - 1);
                }
            }
            return;
        }
        if inside(mouse, 22.0, 482.0, 346.0, 48.0) {
            self.show_history = true;
            self.history_page = 0;
            return;
        }
        if inside(mouse, 22.0, 536.0, 346.0, 42.0) {
            match store(&backup_path(), &self.save) {
                Ok(()) => self.toast("Backup exported to your app data folder.".into()),
                Err(error) => self.toast(format!("Backup failed: {error}")),
            }
        } else if inside(mouse, 22.0, 589.0, 346.0, 42.0) {
            match load(&backup_path()) {
                Ok(save) => {
                    self.save = save;
                    self.save_blocked = false;
                    self.persist();
                    self.toast("Backup restored.".into());
                }
                Err(error) => self.toast(format!("Restore failed: {error}")),
            }
        } else if self.save_blocked && inside(mouse, 22.0, 666.0, 346.0, 48.0) {
            self.save = GameSave::default();
            self.save.starter_pack_claimed = true;
            self.save.add_cards(&starter_cards(&self.database));
            self.save_blocked = false;
            self.persist();
            self.toast("Started a new local collection.".into());
        }
    }

    fn claim_daily(&mut self) {
        match claim_daily_reward(&mut self.save, current_day()) {
            Ok(amount) => {
                self.persist();
                self.toast(format!("Daily gift collected: +{amount} coins!"));
            }

            Err(error) => self.toast(error),
        }
    }

    fn play_reveal(&self) {
        #[cfg(target_os = "android")]
        if let Some(sound) = &self.sound {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.2,
                },
            );
        }
    }

    fn handle_text_input(&mut self) {
        if !self.search_active {
            return;
        }
        while let Some(character) = get_char_pressed() {
            if !character.is_control() && self.search.len() < 24 {
                self.search.push(character);
                self.collection_page = 0;
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            self.search.pop();
            self.collection_page = 0;
        }
    }

    fn draw(&self, time: f32, delta: f32) {
        draw_rectangle(0.0, 0.0, W, H, Color::from_rgba(24, 25, 43, 255));
        self.draw_header();
        match self.screen {
            Screen::Home => self.draw_home(time),
            Screen::Packs => self.draw_packs(time),
            Screen::Collection => self.draw_collection(),
            Screen::Shop => self.draw_shop(),
            Screen::Profile => self.draw_profile(),
        }
        self.draw_navigation();
        if !self.notice.is_empty() && time <= self.notice_until {
            panel(16.0, 718.0, 358.0, 47.0, Color::from_rgba(54, 46, 75, 250));
            text_fit(
                &self.notice,
                27.0,
                751.0,
                15.0,
                Color::from_rgba(255, 231, 173, 255),
                330.0,
            );
        }
        if delta < 0.0 {
            draw_text("", 0.0, 0.0, 1.0, WHITE);
        }
    }

    fn draw_header(&self) {
        draw_text(
            "CREATURE",
            22.0,
            39.0,
            14.0,
            Color::from_rgba(186, 183, 212, 255),
        );
        draw_text(
            "PACK",
            22.0,
            70.0,
            28.0,
            Color::from_rgba(255, 226, 151, 255),
        );
        draw_text(
            &self.save.player_name,
            22.0,
            102.0,
            15.0,
            Color::from_rgba(222, 221, 239, 255),
        );
        panel(256.0, 27.0, 112.0, 43.0, Color::from_rgba(57, 48, 77, 255));
        draw_circle(275.0, 48.0, 9.0, Color::from_rgba(255, 210, 100, 255));
        draw_text(&format!("{}", self.save.coins), 291.0, 54.0, 20.0, WHITE);
        draw_text("✦", 354.0, 35.0, 12.0, Color::from_rgba(255, 250, 202, 255));
        draw_line(
            20.0,
            119.0,
            370.0,
            119.0,
            1.0,
            Color::from_rgba(73, 72, 98, 255),
        );
    }

    fn draw_home(&self, time: f32) {
        draw_text("A little wonder is waiting.", 23.0, 158.0, 20.0, WHITE);
        draw_text(
            "Your story, one card at a time.",
            23.0,
            181.0,
            14.0,
            Color::from_rgba(183, 184, 209, 255),
        );
        self.draw_featured(time);
        panel(20.0, 428.0, 350.0, 118.0, Color::from_rgba(37, 39, 61, 255));
        draw_text(
            "COLLECTION JOURNEY",
            39.0,
            459.0,
            13.0,
            Color::from_rgba(187, 190, 219, 255),
        );
        let total = self.database.cards.len();
        let owned = self
            .save
            .owned
            .keys()
            .filter(|id| self.database.cards.iter().any(|card| &card.id == *id))
            .count();
        draw_text(&format!("{owned} / {total}"), 39.0, 495.0, 25.0, WHITE);
        let percentage = owned as f32 / total.max(1) as f32;
        draw_rectangle(145.0, 482.0, 194.0, 12.0, Color::from_rgba(70, 70, 91, 255));
        draw_rectangle(
            145.0,
            482.0,
            194.0 * percentage,
            12.0,
            Color::from_rgba(117, 207, 159, 255),
        );
        draw_text(
            &format!("{:.0}% discovered", percentage * 100.0),
            145.0,
            514.0,
            13.0,
            Color::from_rgba(179, 218, 196, 255),
        );
        panel(20.0, 558.0, 350.0, 67.0, Color::from_rgba(75, 61, 95, 255));
        draw_circle(49.0, 592.0, 15.0, Color::from_rgba(255, 218, 112, 255));
        draw_text("✦", 42.0, 598.0, 18.0, Color::from_rgba(111, 82, 47, 255));
        draw_text(
            "DAILY GIFT",
            76.0,
            582.0,
            13.0,
            Color::from_rgba(247, 220, 159, 255),
        );
        draw_text(
            if self.save.last_daily_day == Some(current_day()) {
                "Ready tomorrow"
            } else {
                "+300 coins waiting"
            },
            76.0,
            605.0,
            16.0,
            WHITE,
        );
        button(270.0, 571.0, 84.0, 40.0, "COLLECT", true);
        panel(20.0, 641.0, 350.0, 94.0, Color::from_rgba(41, 53, 65, 255));
        draw_text("A pack of surprises", 39.0, 675.0, 19.0, WHITE);
        draw_text(
            "Five new friends. Which one will you find?",
            39.0,
            698.0,
            13.0,
            Color::from_rgba(183, 201, 210, 255),
        );
        draw_text(
            "OPEN  ›",
            274.0,
            718.0,
            14.0,
            Color::from_rgba(255, 222, 140, 255),
        );
    }

    fn draw_featured(&self, time: f32) {
        let bounds = (20.0, 202.0, 350.0, 208.0);
        let pack = &self.database.packs[0];
        panel(
            bounds.0,
            bounds.1,
            bounds.2,
            bounds.3,
            Color::from_rgba(44, 64, 62, 255),
        );
        let sway = (time * 1.2).sin() * 3.0;
        draw_pack_art(246.0 + sway, 223.0, 91.0, 153.0, pack.color, "MEADOW");
        draw_text(
            "FEATURED SET",
            40.0,
            236.0,
            12.0,
            Color::from_rgba(163, 223, 180, 255),
        );
        text_fit(&self.database.sets[0].name, 40.0, 269.0, 21.0, WHITE, 186.0);
        draw_text(
            "100 original discoveries",
            40.0,
            296.0,
            13.0,
            Color::from_rgba(199, 222, 202, 255),
        );
        draw_text(
            "Three sets · 300 unique cards",
            40.0,
            323.0,
            13.0,
            Color::from_rgba(199, 222, 202, 255),
        );
        draw_text(
            "7 rarity tiers",
            40.0,
            348.0,
            13.0,
            Color::from_rgba(255, 218, 142, 255),
        );
        draw_text(
            "COLLECT",
            40.0,
            382.0,
            12.0,
            Color::from_rgba(255, 230, 173, 255),
        );
    }

    fn draw_packs(&self, time: f32) {
        draw_text("Choose your little mystery", 22.0, 158.0, 20.0, WHITE);
        if let Some(cards) = &self.pull {
            self.draw_reveal(cards, time);
            return;
        }
        draw_text(
            "Five cards · 100 coins · Duplicate-friendly",
            22.0,
            181.0,
            13.0,
            Color::from_rgba(184, 184, 210, 255),
        );
        for (index, pack) in self.database.packs.iter().enumerate() {
            let y = 201.0 + index as f32 * 93.0;
            panel(
                20.0,
                y,
                350.0,
                82.0,
                if index == self.selected_pack {
                    Color::from_rgba(63, 61, 87, 255)
                } else {
                    Color::from_rgba(37, 39, 61, 255)
                },
            );
            draw_pack_art(31.0, y + 9.0, 45.0, 64.0, pack.color, "");
            text_fit(&pack.name, 88.0, y + 34.0, 17.0, WHITE, 200.0);
            draw_text(
                &format!("{} coins", pack.price),
                88.0,
                y + 59.0,
                13.0,
                Color::from_rgba(202, 200, 220, 255),
            );
            if index == self.selected_pack {
                draw_text(
                    "✓",
                    338.0,
                    y + 44.0,
                    22.0,
                    Color::from_rgba(175, 237, 191, 255),
                );
            }
        }
        panel(20.0, 491.0, 350.0, 119.0, Color::from_rgba(39, 39, 62, 255));
        draw_text(
            "TRANSPARENT ODDS · PER CARD",
            37.0,
            519.0,
            12.0,
            Color::from_rgba(194, 193, 221, 255),
        );
        draw_text(
            "Common 55%  ·  Uncommon 25%  ·  Rare 12%",
            37.0,
            545.0,
            12.0,
            WHITE,
        );
        draw_text(
            "Epic 5%  ·  Legendary 2%  ·  Mythical 0.8%",
            37.0,
            566.0,
            11.0,
            WHITE,
        );
        draw_text(
            "Secret Rare 0.2%",
            37.0,
            587.0,
            11.0,
            Color::from_rgba(255, 216, 139, 255),
        );
        button(
            22.0,
            628.0,
            346.0,
            64.0,
            "OPEN BOOSTER  ·  100 COINS",
            self.save.coins >= 100,
        );
        draw_text(
            "No timers. Your next pack is always up to you.",
            40.0,
            718.0,
            13.0,
            Color::from_rgba(172, 176, 202, 255),
        );
        let _ = time;
    }

    fn draw_reveal(&self, cards: &[Card], time: f32) {
        if self.pull_summary {
            draw_text(
                "A little more magic for your journal",
                22.0,
                197.0,
                18.0,
                WHITE,
            );
            for (index, card) in cards.iter().enumerate() {
                let y = 225.0 + index as f32 * 77.0;
                let set = self.database.sets.iter().find(|set| set.id == card.set_id);
                panel(22.0, y, 346.0, 67.0, Color::from_rgba(42, 44, 66, 255));
                draw_circle(
                    56.0,
                    y + 33.0,
                    22.0,
                    rgba(set.map(|set| set.color).unwrap_or([90, 90, 115]), 255),
                );
                draw_creature_icon(card, 56.0, y + 33.0, 14.0);
                text_fit(&card.creature_name, 92.0, y + 29.0, 15.0, WHITE, 205.0);
                draw_text(
                    card.rarity.label(),
                    92.0,
                    y + 51.0,
                    11.0,
                    rgba(rarity_color(card.rarity), 255),
                );
                let quantity = owned_quantity(&self.save, &card.id);
                draw_text(
                    &format!("×{quantity}"),
                    324.0,
                    y + 39.0,
                    14.0,
                    Color::from_rgba(239, 230, 196, 255),
                );
            }
            button(25.0, 680.0, 340.0, 62.0, "CONTINUE COLLECTING", true);
            return;
        }
        let card = &cards[self.reveal_index.min(cards.len() - 1)];
        draw_text(
            &format!("CARD {} OF {}", self.reveal_index + 1, cards.len()),
            22.0,
            197.0,
            12.0,
            Color::from_rgba(186, 186, 214, 255),
        );
        draw_big_card(card, &self.database, 77.0, 228.0, 236.0, 357.0, time);
        let dots = (0..cards.len())
            .map(|index| {
                let color = if index <= self.reveal_index {
                    Color::from_rgba(255, 221, 142, 255)
                } else {
                    Color::from_rgba(86, 87, 112, 255)
                };
                draw_circle(168.0 + index as f32 * 14.0, 612.0, 4.0, color);
                index
            })
            .count();
        let _ = dots;
        draw_text(
            if self.reveal_index + 1 == cards.len() {
                "YOUR FIVE NEW FINDS"
            } else {
                "A NEW FRIEND REVEALED"
            },
            22.0,
            653.0,
            14.0,
            Color::from_rgba(205, 206, 225, 255),
        );
        button(
            25.0,
            680.0,
            340.0,
            62.0,
            if self.reveal_index + 1 == cards.len() {
                "SEE YOUR COLLECTION"
            } else {
                "REVEAL NEXT CARD  ›"
            },
            true,
        );
    }

    fn draw_collection(&self) {
        draw_text("Your collection", 22.0, 158.0, 21.0, WHITE);
        let owned = self
            .save
            .owned
            .keys()
            .filter(|id| self.database.cards.iter().any(|card| &card.id == *id))
            .count();
        draw_text(
            &format!(
                "{owned} unique finds  ·  {} cards total",
                self.save.total_cards
            ),
            22.0,
            181.0,
            13.0,
            Color::from_rgba(184, 184, 210, 255),
        );
        if let Some(id) = &self.detail_card {
            if let Some(card) = self.database.cards.iter().find(|card| &card.id == id) {
                draw_big_card(
                    card,
                    &self.database,
                    77.0,
                    207.0,
                    236.0,
                    357.0,
                    get_time() as f32,
                );
                let quantity = owned_quantity(&self.save, &card.id);
                draw_text(
                    &format!("Owned: {quantity}  ·  {} rarity", card.rarity.label()),
                    27.0,
                    590.0,
                    14.0,
                    Color::from_rgba(229, 220, 241, 255),
                );
                draw_text(
                    &format!("Appearance: {}", card.appearance.trim()),
                    27.0,
                    617.0,
                    13.0,
                    WHITE,
                );
                draw_text(
                    &format!("Personality: {}", card.temperament),
                    27.0,
                    643.0,
                    13.0,
                    WHITE,
                );
                text_fit(
                    &card.description,
                    27.0,
                    668.0,
                    12.0,
                    Color::from_rgba(194, 193, 218, 255),
                    335.0,
                );
                button(22.0, 692.0, 346.0, 52.0, "BACK TO COLLECTION", true);
            }
            return;
        }
        panel(22.0, 194.0, 346.0, 42.0, Color::from_rgba(39, 41, 63, 255));
        draw_text("⌕", 34.0, 222.0, 24.0, Color::from_rgba(189, 191, 222, 255));
        let prompt = if self.search.is_empty() {
            "Search creatures..."
        } else {
            &self.search
        };
        text_fit(
            prompt,
            67.0,
            220.0,
            16.0,
            if self.search_active {
                WHITE
            } else {
                Color::from_rgba(180, 181, 207, 255)
            },
            280.0,
        );
        let set_label = if self.selected_set == 0 {
            "All sets".to_owned()
        } else {
            self.database.sets[self.selected_set - 1].name.clone()
        };
        let rarity_label = self
            .selected_rarity
            .map(Rarity::label)
            .unwrap_or("All rarities");
        filter_chip(22.0, 244.0, 170.0, &set_label);
        filter_chip(198.0, 244.0, 170.0, rarity_label);
        panel(22.0, 289.0, 346.0, 36.0, Color::from_rgba(38, 42, 59, 255));
        draw_text(
            if self.show_missing {
                "◉ Showing every card · missing cards dimmed"
            } else {
                "○ Showing owned cards only · tap to include missing"
            },
            31.0,
            313.0,
            11.0,
            Color::from_rgba(191, 198, 218, 255),
        );
        let cards = filtered_cards(
            &self.database,
            &self.save,
            self.current_set_filter(),
            self.selected_rarity,
            &self.search,
            self.show_missing,
        );
        let start = (self.collection_page * 7).min(cards.len());
        let end = (start + 7).min(cards.len());
        if cards.is_empty() {
            draw_text(
                "No cards match those filters yet.",
                34.0,
                376.0,
                16.0,
                Color::from_rgba(192, 193, 215, 255),
            );
        }
        for (index, card) in cards[start..end].iter().enumerate() {
            let y = 334.0 + index as f32 * 59.0;
            let quantity = owned_quantity(&self.save, &card.id);
            let card_set = self.database.sets.iter().find(|set| set.id == card.set_id);
            let color = if quantity > 0 {
                card_set.map(|set| set.color).unwrap_or([85, 91, 113])
            } else {
                [57, 57, 75]
            };
            panel(22.0, y, 346.0, 53.0, Color::from_rgba(39, 41, 60, 255));
            draw_circle(
                48.0,
                y + 26.0,
                17.0,
                rgba(color, if quantity > 0 { 255 } else { 110 }),
            );
            draw_creature_icon(card, 48.0, y + 27.0, 11.0);
            let name = if quantity > 0 {
                card.creature_name.as_str()
            } else {
                "???  ·  undiscovered"
            };
            text_fit(
                name,
                74.0,
                y + 24.0,
                15.0,
                if quantity > 0 {
                    WHITE
                } else {
                    Color::from_rgba(142, 143, 166, 255)
                },
                182.0,
            );
            draw_text(
                &format!("{} · #{}", card.rarity.label(), card.number),
                74.0,
                y + 42.0,
                10.0,
                Color::from_rgba(173, 176, 201, 255),
            );
            if quantity > 0 {
                draw_circle(344.0, y + 26.0, 13.0, Color::from_rgba(76, 80, 105, 255));
                draw_text(&quantity.to_string(), 339.0, y + 31.0, 14.0, WHITE);
            }
        }
        let pages = cards.len().div_ceil(7).max(1);
        draw_text(
            "‹ PREV",
            31.0,
            765.0,
            11.0,
            Color::from_rgba(218, 215, 237, 255),
        );
        draw_text(
            &format!(
                "PAGE {} / {} · {} RESULTS",
                self.collection_page + 1,
                pages,
                cards.len()
            ),
            119.0,
            765.0,
            10.0,
            Color::from_rgba(155, 159, 187, 255),
        );
        draw_text(
            "NEXT ›",
            315.0,
            765.0,
            11.0,
            Color::from_rgba(218, 215, 237, 255),
        );
    }

    fn draw_shop(&self) {
        draw_text("The free little shop", 22.0, 158.0, 21.0, WHITE);
        draw_text(
            "Coins come from play, never a checkout.",
            22.0,
            181.0,
            13.0,
            Color::from_rgba(184, 184, 210, 255),
        );
        panel(22.0, 202.0, 346.0, 79.0, Color::from_rgba(77, 62, 94, 255));
        draw_circle(55.0, 241.0, 18.0, Color::from_rgba(255, 219, 117, 255));
        draw_text("✦", 48.0, 247.0, 19.0, Color::from_rgba(111, 82, 47, 255));
        draw_text("Daily welcome gift", 87.0, 235.0, 17.0, WHITE);
        draw_text(
            &format!("+{DAILY_REWARD} coins · no streak required"),
            87.0,
            258.0,
            12.0,
            Color::from_rgba(220, 206, 232, 255),
        );
        panel(22.0, 298.0, 346.0, 77.0, Color::from_rgba(42, 56, 65, 255));
        draw_text(
            "FIRST DISCOVERY",
            40.0,
            328.0,
            14.0,
            Color::from_rgba(175, 230, 193, 255),
        );
        draw_text("Find one card · +100 coins", 40.0, 352.0, 13.0, WHITE);
        panel(22.0, 384.0, 346.0, 77.0, Color::from_rgba(48, 47, 71, 255));
        draw_text(
            "LITTLE LIBRARY",
            40.0,
            414.0,
            14.0,
            Color::from_rgba(217, 190, 252, 255),
        );
        draw_text(
            "Own 25 different cards · +250 coins",
            40.0,
            438.0,
            13.0,
            WHITE,
        );
        let progress = self.save.owned.len();
        draw_text(
            &format!("{progress} / 25 different cards"),
            42.0,
            477.0,
            13.0,
            Color::from_rgba(180, 183, 211, 255),
        );
        button(
            22.0,
            506.0,
            346.0,
            52.0,
            "COLLECT DAILY GIFT  ·  +300",
            true,
        );
        panel(22.0, 581.0, 346.0, 110.0, Color::from_rgba(41, 44, 62, 255));
        draw_text(
            "OPEN ANY PACK",
            41.0,
            614.0,
            14.0,
            Color::from_rgba(255, 218, 143, 255),
        );
        draw_text(
            "100 coins · five cards · no cooldown",
            41.0,
            640.0,
            13.0,
            WHITE,
        );
        let missions_today = if self.save.last_mission_day == Some(current_day()) {
            self.save.pack_missions_claimed
        } else {
            0
        };
        draw_text(
            &format!("Pack mission: +50 coins · {missions_today}/3 today"),
            41.0,
            664.0,
            12.0,
            Color::from_rgba(183, 184, 208, 255),
        );
    }

    fn draw_profile(&self) {
        if self.show_history {
            draw_text("Booster opening history", 22.0, 158.0, 21.0, WHITE);
            draw_text(
                "Your latest discoveries, saved on this device.",
                22.0,
                181.0,
                13.0,
                Color::from_rgba(184, 184, 210, 255),
            );
            let pages = self.save.history.len().div_ceil(6).max(1);
            if self.save.history.is_empty() {
                draw_text(
                    "Your first opened pack will appear here.",
                    35.0,
                    252.0,
                    15.0,
                    Color::from_rgba(192, 193, 215, 255),
                );
            }
            for index in 0..6 {
                let record_index = self
                    .save
                    .history
                    .len()
                    .checked_sub(self.history_page * 6 + index + 1);
                let Some(record) = record_index.and_then(|index| self.save.history.get(index))
                else {
                    continue;
                };
                let y = 202.0 + index as f32 * 69.0;
                panel(22.0, y, 346.0, 61.0, Color::from_rgba(42, 44, 66, 255));
                text_fit(&record.pack_name, 39.0, y + 26.0, 15.0, WHITE, 285.0);
                let names = record
                    .cards
                    .iter()
                    .filter_map(|id| self.database.cards.iter().find(|card| &card.id == id))
                    .take(3)
                    .map(|card| card.creature_name.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ");
                text_fit(
                    &format!(
                        "Day {} · {} cards · {names}",
                        record.opened_at_day,
                        record.cards.len()
                    ),
                    39.0,
                    y + 47.0,
                    10.0,
                    Color::from_rgba(183, 184, 208, 255),
                    307.0,
                );
            }
            draw_text(
                "‹ PREV",
                31.0,
                666.0,
                11.0,
                Color::from_rgba(218, 215, 237, 255),
            );
            draw_text(
                &format!("PAGE {} / {}", self.history_page + 1, pages),
                164.0,
                666.0,
                11.0,
                Color::from_rgba(155, 159, 187, 255),
            );
            draw_text(
                "NEXT ›",
                315.0,
                666.0,
                11.0,
                Color::from_rgba(218, 215, 237, 255),
            );
            button(22.0, 690.0, 346.0, 52.0, "BACK TO PROFILE", true);
            return;
        }
        draw_text("Your little profile", 22.0, 158.0, 21.0, WHITE);
        panel(22.0, 187.0, 346.0, 112.0, Color::from_rgba(50, 49, 73, 255));
        draw_circle(67.0, 242.0, 34.0, Color::from_rgba(142, 108, 186, 255));
        draw_text("✦", 52.0, 252.0, 30.0, Color::from_rgba(255, 229, 154, 255));
        draw_text(&self.save.player_name, 116.0, 234.0, 20.0, WHITE);
        draw_text(
            "THE CURIOUS COLLECTOR",
            116.0,
            258.0,
            11.0,
            Color::from_rgba(193, 187, 220, 255),
        );
        let unique = self.save.owned.len();
        draw_text(
            &format!("{} packs opened", self.save.opened_packs),
            29.0,
            337.0,
            17.0,
            WHITE,
        );
        draw_text(
            &format!("{} cards found · {unique} unique", self.save.total_cards),
            29.0,
            366.0,
            15.0,
            Color::from_rgba(192, 193, 217, 255),
        );
        draw_text(
            &format!("{} achievements earned", self.save.achievements.len()),
            29.0,
            394.0,
            15.0,
            Color::from_rgba(192, 193, 217, 255),
        );
        draw_text(
            "SETS IN YOUR JOURNAL",
            29.0,
            434.0,
            12.0,
            Color::from_rgba(195, 190, 218, 255),
        );
        for (index, set) in self.database.sets.iter().enumerate() {
            let (owned, total) = set_progress(&self.database, &self.save, &set.id);
            draw_text(
                &format!("{}  {owned}/{total}", set.name),
                29.0,
                457.0 + index as f32 * 20.0,
                12.0,
                WHITE,
            );
        }
        if let Some(last) = self.save.history.last() {
            draw_text(
                "MOST RECENT PACK",
                29.0,
                497.0,
                11.0,
                Color::from_rgba(195, 190, 218, 255),
            );
            text_fit(
                &format!("{} · {} cards", last.pack_name, last.cards.len()),
                29.0,
                510.0,
                12.0,
                WHITE,
                320.0,
            );
            draw_text(
                "VIEW HISTORY  ›",
                259.0,
                510.0,
                10.0,
                Color::from_rgba(255, 218, 143, 255),
            );
        } else {
            draw_text(
                "No booster packs opened yet.",
                29.0,
                510.0,
                12.0,
                Color::from_rgba(172, 176, 202, 255),
            );
        }
        button(22.0, 536.0, 346.0, 42.0, "EXPORT BACKUP", true);
        button(22.0, 589.0, 346.0, 42.0, "RESTORE BACKUP", true);
        if self.save_blocked {
            draw_text(
                "Save not read; progress is not being overwritten.",
                26.0,
                650.0,
                11.0,
                Color::from_rgba(255, 189, 160, 255),
            );
            button(
                22.0,
                666.0,
                346.0,
                48.0,
                "START FRESH (OVERWRITES SAVE)",
                true,
            );
        } else {
            draw_text(
                "Backups live in the app data folder.",
                29.0,
                656.0,
                12.0,
                Color::from_rgba(172, 176, 202, 255),
            );
            draw_text(
                "Achievements",
                29.0,
                693.0,
                12.0,
                Color::from_rgba(195, 190, 218, 255),
            );
            text_fit(
                &achievement_names(&self.save),
                29.0,
                715.0,
                11.0,
                Color::from_rgba(221, 219, 237, 255),
                330.0,
            );
        }
    }

    fn draw_navigation(&self) {
        draw_rectangle(0.0, 778.0, W, 66.0, Color::from_rgba(31, 31, 50, 255));
        draw_line(
            0.0,
            778.0,
            W,
            778.0,
            1.0,
            Color::from_rgba(75, 74, 100, 255),
        );
        let labels = ["Home", "Packs", "Cards", "Shop", "Profile"];
        for (index, label) in labels.iter().enumerate() {
            let center = 39.0 + index as f32 * 78.0;
            let screen = [
                Screen::Home,
                Screen::Packs,
                Screen::Collection,
                Screen::Shop,
                Screen::Profile,
            ][index];
            let active = self.screen == screen;
            draw_circle(
                center,
                799.0,
                3.5,
                if active {
                    Color::from_rgba(255, 221, 147, 255)
                } else {
                    Color::from_rgba(111, 113, 141, 255)
                },
            );
            draw_text(
                label,
                center - measure_text(label, None, 12, 1.0).width * 0.5,
                827.0,
                12.0,
                if active {
                    Color::from_rgba(255, 229, 165, 255)
                } else {
                    Color::from_rgba(156, 159, 187, 255)
                },
            );
        }
    }
}

fn starter_cards(database: &CardDatabase) -> Vec<Card> {
    database
        .cards
        .iter()
        .filter(|card| card.set_id == "meadow" && card.number <= 5)
        .cloned()
        .collect()
}

fn achievement_names(save: &GameSave) -> String {
    [
        ("first_find", "First Find"),
        ("pack_explorer", "Pack Explorer"),
        ("hundred_cards", "Hundred Cards"),
        ("set_starter", "Little Library"),
    ]
    .iter()
    .filter(|(id, _)| save.achievements.contains(*id))
    .map(|(_, name)| *name)
    .collect::<Vec<_>>()
    .join("  ·  ")
}

fn draw_background(time: f32) {
    let glow = (time.sin() * 0.5 + 0.5) * 0.02;
    let tint = Color::from_rgba(94, 81, 128, (glow * 255.0) as u8);
    draw_circle(75.0, 190.0, 132.0, tint);
    draw_circle(
        323.0,
        521.0,
        172.0,
        Color::from_rgba(64, 106, 115, (glow * 220.0) as u8),
    );
}

fn draw_pack_art(x: f32, y: f32, width: f32, height: f32, color: [u8; 3], title: &str) {
    let base = rgba(color, 255);
    draw_rectangle(
        x + 2.0,
        y + 4.0,
        width,
        height,
        Color::from_rgba(12, 16, 25, 95),
    );
    draw_rectangle(x, y, width, height, base);
    draw_rectangle(
        x + 5.0,
        y + 6.0,
        width - 10.0,
        height - 12.0,
        Color::from_rgba(255, 255, 255, 22),
    );
    draw_circle(
        x + width * 0.5,
        y + height * 0.53,
        width * 0.29,
        Color::from_rgba(255, 224, 152, 150),
    );
    draw_circle(
        x + width * 0.5,
        y + height * 0.53,
        width * 0.21,
        Color::from_rgba(255, 235, 190, 190),
    );
    for i in 0..5 {
        let px = x + width * (0.25 + i as f32 * 0.12);
        let py = y + height * 0.83;
        draw_circle(px, py, 1.5, Color::from_rgba(255, 245, 204, 170));
    }
    if !title.is_empty() {
        let font_size = if width > 70.0 { 8 } else { 5 };
        let text = if title.len() > 8 { &title[..8] } else { title };
        let label = measure_text(text, None, font_size, 1.0).width;
        draw_text(
            text,
            x + (width - label) * 0.5,
            y + height * 0.17,
            font_size as f32,
            WHITE,
        );
    }
}

fn draw_big_card(
    card: &Card,
    database: &CardDatabase,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    time: f32,
) {
    let set = database.sets.iter().find(|set| set.id == card.set_id);
    let color = set.map(|set| set.color).unwrap_or([111, 131, 146]);
    let rarity = rarity_color(card.rarity);
    draw_rectangle(
        x + 5.0,
        y + 8.0,
        width,
        height,
        Color::from_rgba(0, 0, 0, 110),
    );
    draw_rectangle(x, y, width, height, rgba(rarity, 255));
    draw_rectangle(
        x + 4.0,
        y + 4.0,
        width - 8.0,
        height - 8.0,
        rgba(color, 255),
    );
    draw_rectangle(
        x + 11.0,
        y + 11.0,
        width - 22.0,
        height - 22.0,
        Color::from_rgba(247, 232, 203, 255),
    );
    draw_text(
        &card.rarity.label().to_uppercase(),
        x + 20.0,
        y + 37.0,
        10.0,
        Color::from_rgba(77, 66, 75, 255),
    );
    draw_text(
        &format!("#{:03}", card.number),
        x + width - 58.0,
        y + 37.0,
        10.0,
        Color::from_rgba(77, 66, 75, 255),
    );
    let center = vec2(x + width * 0.5, y + height * 0.47);
    let orbit = width * 0.27;
    draw_circle(
        center.x,
        center.y,
        width * 0.34 + (time * 2.2).sin().abs() * 3.0,
        Color::from_rgba(255, 255, 255, 55),
    );
    draw_circle(center.x, center.y, width * 0.31, rgba(color, 100));
    draw_creature_icon(card, center.x, center.y, width * 0.17);
    for i in 0..6 {
        let angle = time * 0.6 + i as f32 * std::f32::consts::TAU / 6.0;
        let px = center.x + angle.cos() * orbit;
        let py = center.y + angle.sin() * orbit * 0.72;
        draw_circle(px, py, 2.2, rgba(rarity, 220));
    }
    let name = &card.creature_name;
    let name_width = measure_text(name, None, 23, 1.0).width;
    draw_text(
        name,
        x + (width - name_width.min(width - 24.0)) * 0.5,
        y + height - 77.0,
        23.0,
        Color::from_rgba(47, 43, 59, 255),
    );
    let subtitle = format!("{} · {}", card.element, card.temperament);
    let subtitle_width = measure_text(&subtitle, None, 12, 1.0).width;
    draw_text(
        &subtitle,
        x + (width - subtitle_width) * 0.5,
        y + height - 55.0,
        12.0,
        Color::from_rgba(92, 83, 99, 255),
    );
    let set_name = set.map(|set| set.name.as_str()).unwrap_or("Unknown Set");
    let set_width = measure_text(set_name, None, 10, 1.0).width;
    draw_text(
        set_name,
        x + (width - set_width) * 0.5,
        y + height - 30.0,
        10.0,
        Color::from_rgba(113, 99, 104, 255),
    );
}

fn draw_creature_icon(card: &Card, x: f32, y: f32, radius: f32) {
    let color = match card.element.as_str() {
        "Verdant" => [84, 150, 100],
        "Ember" => [217, 112, 75],
        "Tide" => [76, 146, 190],
        "Stone" => [151, 134, 113],
        "Gale" => [141, 181, 196],
        "Lumen" => [224, 187, 88],
        _ => [129, 113, 164],
    };
    draw_circle(x, y, radius, rgba(color, 255));
    draw_circle(
        x - radius * 0.31,
        y - radius * 0.06,
        radius * 0.11,
        Color::from_rgba(31, 37, 48, 255),
    );
    draw_circle(
        x + radius * 0.31,
        y - radius * 0.06,
        radius * 0.11,
        Color::from_rgba(31, 37, 48, 255),
    );
    draw_circle(
        x - radius * 0.34,
        y - radius * 0.4,
        radius * 0.25,
        rgba(color, 255),
    );
    draw_circle(
        x + radius * 0.34,
        y - radius * 0.4,
        radius * 0.25,
        rgba(color, 255),
    );
    draw_line(
        x - radius * 0.18,
        y + radius * 0.32,
        x + radius * 0.18,
        y + radius * 0.32,
        (radius * 0.08).max(1.0),
        Color::from_rgba(61, 48, 59, 255),
    );
}

fn rarity_color(rarity: Rarity) -> [u8; 3] {
    match rarity {
        Rarity::Common => [174, 178, 191],
        Rarity::Uncommon => [108, 194, 144],
        Rarity::Rare => [99, 169, 219],
        Rarity::Epic => [170, 123, 221],
        Rarity::Legendary => [235, 173, 84],
        Rarity::Mythical => [236, 119, 158],
        Rarity::SecretRare => [255, 220, 124],
    }
}

fn panel(x: f32, y: f32, width: f32, height: f32, color: Color) {
    draw_rectangle(x, y + 3.0, width, height, Color::from_rgba(12, 13, 24, 100));
    draw_rectangle(x, y, width, height, color);
    draw_rectangle_lines(
        x,
        y,
        width,
        height,
        1.0,
        Color::from_rgba(255, 255, 255, 18),
    );
}

fn button(x: f32, y: f32, width: f32, height: f32, label: &str, enabled: bool) {
    let color = if enabled {
        Color::from_rgba(214, 174, 100, 255)
    } else {
        Color::from_rgba(81, 79, 96, 255)
    };
    draw_rectangle(x, y + 3.0, width, height, Color::from_rgba(12, 13, 24, 100));
    draw_rectangle(x, y, width, height, color);
    let fitted = fit_text(label, 15, width - 18.0);
    let text_width = measure_text(&fitted, None, 15, 1.0).width;
    draw_text(
        &fitted,
        x + (width - text_width) * 0.5,
        y + height * 0.63,
        15.0,
        Color::from_rgba(52, 45, 54, 255),
    );
}

fn filter_chip(x: f32, y: f32, width: f32, label: &str) {
    panel(x, y, width, 36.0, Color::from_rgba(47, 48, 70, 255));
    text_fit(
        label,
        x + 12.0,
        y + 23.0,
        12.0,
        Color::from_rgba(222, 220, 239, 255),
        width - 24.0,
    );
    draw_text(
        "⌄",
        x + width - 22.0,
        y + 24.0,
        14.0,
        Color::from_rgba(183, 184, 209, 255),
    );
}

fn text_fit(text: &str, x: f32, y: f32, font_size: f32, color: Color, max_width: f32) {
    let fitted = fit_text(text, font_size as u16, max_width);
    draw_text(&fitted, x, y, font_size, color);
}

fn fit_text(text: &str, font_size: u16, max_width: f32) -> String {
    if measure_text(text, None, font_size, 1.0).width <= max_width {
        return text.to_owned();
    }
    let mut shortened = text.to_owned();
    while !shortened.is_empty()
        && measure_text(&format!("{shortened}…"), None, font_size, 1.0).width > max_width
    {
        shortened.pop();
    }
    format!("{shortened}…")
}

fn rgba(color: [u8; 3], alpha: u8) -> Color {
    Color::from_rgba(color[0], color[1], color[2], alpha)
}

fn inside(point: Vec2, x: f32, y: f32, width: f32, height: f32) -> bool {
    point.x >= x && point.x <= x + width && point.y >= y && point.y <= y + height
}

#[cfg(target_os = "android")]
fn tone_wave(frequency: f32, duration: f32) -> Vec<u8> {
    let sample_rate = 22_050u32;
    let sample_count = (sample_rate as f32 * duration) as u32;
    let data_size = sample_count * 2;
    let mut wav = Vec::with_capacity(44 + data_size as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for index in 0..sample_count {
        let progress = index as f32 / sample_count as f32;
        let envelope = (1.0 - progress).powf(1.7);
        let fundamental = (std::f32::consts::TAU * frequency * progress * duration).sin();
        let overtone = (std::f32::consts::TAU * frequency * 1.5 * progress * duration).sin() * 0.22;
        let sample = ((fundamental + overtone) * envelope * 11_000.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}
