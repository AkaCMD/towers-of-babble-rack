// English headings follow the installed game's Librarian's Guide / stat labels.
// Descriptions are short explanatory summaries, not computed runtime values.
pub struct Effect {
    pub name: &'static str,
    pub zh_name: &'static str,
    pub en: &'static str,
    pub zh: &'static str,
}

pub fn get(key: &str) -> Option<Effect> {
    let (name, zh_name, en, zh) = match key {
        "damage" => (
            "Damage",
            "伤害",
            "Base damage of a direct hit.",
            "直接命中的基础伤害。",
        ),
        "range" => (
            "Range",
            "射程",
            "How far the tower can attack; bonus range has diminishing returns.",
            "决定战斗塔的攻击距离；额外射程有递减收益。",
        ),
        "attack_speed" => (
            "Attack Speed",
            "攻速",
            "Increases attacks per second, up to 10 per second.",
            "提高每秒攻击次数，游戏上限为每秒 10 次。",
        ),
        "toughness" => (
            "Health",
            "生命",
            "Changes the building's maximum hit points.",
            "改变建筑的最大生命值。",
        ),
        "armor" => (
            "Armor",
            "护甲",
            "Reduces damage taken by a building, with diminishing returns.",
            "降低建筑受到的伤害，护甲越高，新增护甲的收益越低。",
        ),
        "multishot" => (
            "Multishot",
            "多重射击",
            "Adds shots to each attack. Extra shots can apply other specials.",
            "每次攻击额外发射弹丸；额外弹丸可触发其他特殊效果。",
        ),
        "splash" => (
            "Splash",
            "溅射",
            "Hits deal area damage. Higher values increase both radius and damage.",
            "命中时造成范围伤害；数值越高，伤害和范围越大。",
        ),
        "chain" => (
            "Chain",
            "连锁",
            "Shots bounce to extra targets and deal less damage on each bounce.",
            "弹丸会弹向更多目标，每次弹跳后伤害降低。",
        ),
        "pierce" => (
            "Pierce",
            "穿透",
            "Shots continue in a straight line through extra targets.",
            "弹丸沿直线继续飞行，可穿透并命中更多敌人。",
        ),
        "crit" => (
            "Crit",
            "暴击",
            "Increases critical-hit chance and damage. Crit chance caps at 50%.",
            "同时提高暴击概率和暴击伤害；暴击概率最高 50%。",
        ),
        "poison" => (
            "Poison",
            "中毒",
            "Hits deal poison damage over 3 seconds. Multiple applications can overlap.",
            "命中后在 3 秒内持续造成毒伤，多次施加可叠加。",
        ),
        "slow" => (
            "Slow",
            "减速",
            "Hits slow movement for 2 seconds. Reapplying refreshes duration, not strength.",
            "命中后降低移动速度 2 秒；重复施加刷新持续时间，不叠加强度。",
        ),
        "stun" => (
            "Stun",
            "眩晕",
            "Hits can stun for 0.6 seconds; stronger enemies build resistance with each stun.",
            "命中有概率使目标眩晕 0.6 秒；强敌每次被眩晕后会提高抗性。",
        ),
        "knockback" => (
            "Knockback",
            "击退",
            "Pushes enemies away on hit. Minibosses and bosses are immune.",
            "命中时推开敌人；小首领和首领免疫。",
        ),
        "armor_shred" => (
            "Shred",
            "破甲",
            "Hits reduce enemy armor for 4 seconds. Reapplying refreshes the duration.",
            "命中后降低敌方护甲 4 秒；重复施加只刷新持续时间。",
        ),
        "dmg_buff_aura" => (
            "Damage Aura",
            "伤害光环",
            "Increases the damage of nearby buildings.",
            "提高附近建筑的伤害。",
        ),
        "firerate_buff_aura" => (
            "Attack Speed Aura",
            "攻速光环",
            "Increases the attack speed of nearby buildings.",
            "提高附近建筑的攻击速度。",
        ),
        "armor_buff_aura" => (
            "Armor Aura",
            "护甲光环",
            "Increases the armor of nearby buildings.",
            "提高附近建筑的护甲。",
        ),
        "heal_aura" => (
            "Heal Aura",
            "治疗光环",
            "Restores health to nearby buildings every second.",
            "每秒为附近建筑恢复生命。",
        ),
        "slow_aura" => (
            "Slow Aura",
            "减速光环",
            "Slows nearby enemies. Only the stronger of Slow and Slow Aura applies.",
            "减慢附近敌人的移动速度；和 Slow 同时存在时取较强效果。",
        ),
        "burn_aura" => (
            "Burn Aura",
            "灼烧光环",
            "Deals burn damage to nearby enemies every second.",
            "每秒对附近敌人造成灼烧伤害。",
        ),
        "harvest_amount" => (
            "Harvest Amount",
            "采集量",
            "Resources extracted from a node per harvest cycle.",
            "每轮从一个资源点采到的资源量。",
        ),
        "harvest_speed" => (
            "Harvest Speed",
            "采集速度",
            "Higher speed shortens harvesting time and the cooldown afterward.",
            "提高采集速度可缩短采集耗时及之后的冷却。",
        ),
        "multi_harvest" => (
            "Multi Harvest",
            "多重采集",
            "Harvests additional eligible nodes in range each cycle.",
            "每轮可额外采集范围内符合条件的资源点。",
        ),
        "harvest_aura" => (
            "Harvest Aura",
            "采集光环",
            "Increases Harvest Amount and shortens Harvest Interval for nearby buildings.",
            "增加附近建筑的采集量并缩短采集间隔。",
        ),
        _ => return None,
    };
    Some(Effect {
        name,
        zh_name,
        en,
        zh,
    })
}

pub fn label(key: &str) -> &str {
    get(key).map_or(key, |effect| effect.name)
}

pub fn details(key: &str, raw_value: &str) -> Vec<String> {
    let Some(effect) = get(key) else {
        return vec![
            format!("{key} {raw_value}"),
            "未收录此效果说明 / No description available.".into(),
        ];
    };
    vec![
        format!("{} {raw_value} · {}", effect.name, effect.zh_name),
        effect.en.into(),
        effect.zh.into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_names_precede_bilingual_notes_and_values_are_not_converted() {
        let lines = details("armor_shred", "6.8");
        assert_eq!(lines[0], "Shred 6.8 · 破甲");
        assert!(lines[1].contains("4 seconds"));
        assert!(lines[2].contains("4 秒"));
        assert_eq!(label("firerate_buff_aura"), "Attack Speed Aura");
        assert_eq!(label("future_effect"), "future_effect");
    }
}
