// Headings follow the game's Librarian's Guide and stat labels.
// The explanations describe effects, not computed in-game values.
fn lookup(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "damage" => ("Damage", "Base damage of a direct hit."),
        "range" => (
            "Range",
            "How far the tower can attack; bonus range has diminishing returns.",
        ),
        "attack_speed" => (
            "Attack Speed",
            "Increases attacks per second, up to 10 per second.",
        ),
        "toughness" => ("Health", "Changes the building's maximum hit points."),
        "armor" => (
            "Armor",
            "Reduces damage taken by a building, with diminishing returns.",
        ),
        "multishot" => (
            "Multishot",
            "Adds shots to each attack. Extra shots can apply other specials.",
        ),
        "splash" => (
            "Splash",
            "Hits deal area damage. Higher values increase both radius and damage.",
        ),
        "chain" => (
            "Chain",
            "Shots bounce to extra targets and deal less damage on each bounce.",
        ),
        "pierce" => (
            "Pierce",
            "Shots continue in a straight line through extra targets.",
        ),
        "crit" => (
            "Crit",
            "Increases critical-hit chance and damage.\nCrit chance caps at 50%.",
        ),
        "poison" => (
            "Poison",
            "Hits deal poison damage over 3 seconds. Multiple applications can overlap.",
        ),
        "slow" => (
            "Slow",
            "Hits slow movement for 2 seconds. Reapplying refreshes duration, not strength.",
        ),
        "stun" => (
            "Stun",
            "Hits can stun for 0.6 seconds; stronger enemies build resistance with each stun.",
        ),
        "knockback" => (
            "Knockback",
            "Pushes enemies away on hit. Minibosses and bosses are immune.",
        ),
        "armor_shred" => (
            "Shred",
            "Hits reduce enemy armor for 4 seconds. Reapplying refreshes the duration.",
        ),
        "dmg_buff_aura" => ("Damage Aura", "Increases the damage of nearby buildings."),
        "firerate_buff_aura" => (
            "Attack Speed Aura",
            "Increases the attack speed of nearby buildings.",
        ),
        "armor_buff_aura" => ("Armor Aura", "Increases the armor of nearby buildings."),
        "heal_aura" => (
            "Heal Aura",
            "Restores health to nearby buildings every second.",
        ),
        "slow_aura" => (
            "Slow Aura",
            "Slows nearby enemies. Only the stronger of Slow and Slow Aura applies.",
        ),
        "burn_aura" => (
            "Burn Aura",
            "Deals burn damage to nearby enemies every second.",
        ),
        "harvest_amount" => (
            "Harvest Amount",
            "Resources extracted from a node per harvest cycle.",
        ),
        "harvest_speed" => (
            "Harvest Speed",
            "Higher speed shortens harvesting time and the cooldown afterward.",
        ),
        "multi_harvest" => (
            "Multi Harvest",
            "Harvests additional eligible nodes in range each cycle.",
        ),
        "harvest_aura" => (
            "Harvest Aura",
            "Increases Harvest Amount and shortens Harvest Interval for nearby buildings.",
        ),
        _ => return None,
    })
}

pub fn label(key: &str) -> &str {
    lookup(key).map_or(key, |(name, _)| name)
}

pub fn details(key: &str, raw_value: &str) -> Vec<String> {
    let (name, description) = lookup(key).unwrap_or((key, "No description available."));
    vec![format!("{name} {raw_value}"), description.into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_names_and_raw_values_precede_english_explanations() {
        let lines = details("armor_shred", "6.8");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "Shred 6.8");
        assert!(lines[1].contains("4 seconds"));
        assert_eq!(label("firerate_buff_aura"), "Attack Speed Aura");
        assert_eq!(label("future_effect"), "future_effect");
    }
}
