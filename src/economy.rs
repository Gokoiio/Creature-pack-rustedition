use crate::GameSave;

pub const DAILY_REWARD: u64 = 300;

pub fn claim_daily_reward(save: &mut GameSave, today: i64) -> Result<u64, String> {
    if save.last_daily_day == Some(today) {
        return Err("Today's gift has already been collected.".into());
    }
    save.last_daily_day = Some(today);
    save.coins += DAILY_REWARD;
    Ok(DAILY_REWARD)
}

pub fn claim_pack_mission(save: &mut GameSave, today: i64) -> u64 {
    if save.last_mission_day != Some(today) {
        save.last_mission_day = Some(today);
        save.pack_missions_claimed = 0;
    }
    if save.pack_missions_claimed >= 3 {
        return 0;
    }
    save.pack_missions_claimed += 1;
    save.coins += 50;
    50
}

pub fn current_day() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        / 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_reward_is_awarded_once_per_day() {
        let mut save = GameSave::default();
        assert_eq!(claim_daily_reward(&mut save, 200).unwrap(), DAILY_REWARD);
        assert_eq!(save.coins, 800);
        assert!(claim_daily_reward(&mut save, 200).is_err());
        assert_eq!(save.coins, 800);
        claim_daily_reward(&mut save, 201).unwrap();
        assert_eq!(save.coins, 1100);
    }

    #[test]
    fn pack_mission_rewards_three_openings_and_resets_daily() {
        let mut save = GameSave::default();
        assert_eq!(claim_pack_mission(&mut save, 200), 50);
        assert_eq!(claim_pack_mission(&mut save, 200), 50);
        assert_eq!(claim_pack_mission(&mut save, 200), 50);
        assert_eq!(claim_pack_mission(&mut save, 200), 0);
        assert_eq!(save.coins, 650);
        assert_eq!(claim_pack_mission(&mut save, 201), 50);
        assert_eq!(save.coins, 700);
    }
}
