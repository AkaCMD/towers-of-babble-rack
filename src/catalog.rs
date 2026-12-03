use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, de::DeserializeOwned};

use crate::effects;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Kind {
    Tower,
    Harvester,
    ModifierAction,
    ModifierQuality,
}

impl Kind {
    pub const ALL: [Self; 4] = [
        Self::Tower,
        Self::Harvester,
        Self::ModifierAction,
        Self::ModifierQuality,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tower => "Tower",
            Self::Harvester => "Harvester",
            Self::ModifierAction => "Action Mod",
            Self::ModifierQuality => "Quality Mod",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    word: String,
    kind: Kind,
    scrabble: u16,
    budget: f64,
    damage: Option<f64>,
    range: Option<f64>,
    attack_interval: Option<f64>,
    targeting: Option<String>,
    health: Option<f64>,
    armor: Option<f64>,
    harvest_amount: Option<f64>,
    harvest_interval: Option<f64>,
    harvest_range: Option<f64>,
    #[serde(default)]
    harvest_resources: Vec<String>,
    #[serde(default)]
    specials: Vec<Special>,
    #[serde(default)]
    deltas: Vec<Delta>,
}

#[derive(Deserialize)]
struct Special {
    name: String,
    value: f64,
}

#[derive(Deserialize)]
struct Delta {
    stat: String,
    op: String,
    value: f64,
}

#[derive(Deserialize)]
struct Definition {
    w: String,
    p: String,
    d: String,
}

#[derive(Deserialize)]
struct UnitsFile {
    units: Vec<Unit>,
}

#[derive(Deserialize)]
struct DefinitionsFile {
    defs: Vec<Definition>,
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text =
        fs::read_to_string(path).with_context(|| format!("Could not read {}", path.display()))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .with_context(|| format!("Could not parse {}", path.display()))
}

#[derive(Default)]
pub struct Rack {
    letters: String,
    counts: [usize; 26],
}

impl Rack {
    pub fn parse(text: &str) -> Result<Self> {
        let mut rack = Self::default();
        for ch in text.chars().filter(|ch| !ch.is_ascii_whitespace()) {
            ensure!(
                ch.is_ascii_alphabetic(),
                "Only letters A-Z and whitespace are allowed"
            );
            let ch = ch.to_ascii_uppercase();
            rack.letters.push(ch);
            rack.counts[ch as usize - b'A' as usize] += 1;
        }
        Ok(rack)
    }

    pub fn letters(&self) -> &str {
        &self.letters
    }

    pub fn counts(&self) -> [usize; 26] {
        self.counts
    }

    pub fn consume(&self, entry: &Entry) -> Option<Self> {
        if !self.fits(entry) {
            return None;
        }
        let mut needed = entry.counts;
        let mut counts = self.counts;
        let mut letters = self.letters.clone();
        letters.retain(|letter| {
            let i = letter as usize - b'A' as usize;
            if needed[i] == 0 {
                true
            } else {
                needed[i] -= 1;
                counts[i] -= 1;
                false
            }
        });
        Some(Self { letters, counts })
    }

    fn fits(&self, entry: &Entry) -> bool {
        entry.unit.word.len() <= self.letters.len()
            && entry
                .counts
                .iter()
                .zip(self.counts)
                .all(|(&need, have)| usize::from(need) <= have)
    }
}

#[derive(Default)]
pub struct Initials {
    letters: String,
    mask: u32,
}

impl Initials {
    pub fn parse(text: &str) -> Result<Self> {
        let rack = Rack::parse(text)?;
        let mut initials = Self::default();
        for byte in rack.letters().bytes() {
            let bit = 1 << (byte - b'A');
            if initials.mask & bit == 0 {
                initials.letters.push(char::from(byte));
                initials.mask |= bit;
            }
        }
        Ok(initials)
    }

    pub fn letters(&self) -> &str {
        &self.letters
    }

    pub fn mask(&self) -> u32 {
        self.mask
    }

    pub fn matches(&self, entry: &Entry) -> bool {
        self.mask == 0 || self.mask & entry.initial_bit() != 0
    }
}

pub struct Entry {
    unit: Unit,
    definition: Option<Definition>,
    counts: [u8; 26],
}

impl Entry {
    pub fn word(&self) -> &str {
        &self.unit.word
    }

    pub fn initial_bit(&self) -> u32 {
        1 << (self.unit.word.as_bytes()[0] - b'a')
    }

    pub fn kind(&self) -> Kind {
        self.unit.kind
    }

    pub fn counts(&self) -> &[u8; 26] {
        &self.counts
    }

    pub fn summary(&self) -> String {
        let unit = &self.unit;
        unit.specials
            .first()
            .map(|s| format!("{} {}", effects::label(&s.name), s.value))
            .or_else(|| {
                unit.deltas
                    .first()
                    .map(|d| format!("{} {} {}", effects::label(&d.stat), d.op, d.value))
            })
            .or_else(|| {
                (!unit.harvest_resources.is_empty())
                    .then(|| format!("Harvest {}", resource_text(unit)))
            })
            .or_else(|| unit.damage.map(|damage| format!("Damage {damage}")))
            .unwrap_or_default()
    }

    pub fn definition(&self) -> Option<(&str, &str)> {
        self.definition
            .as_ref()
            .map(|def| (def.p.as_str(), def.d.as_str()))
    }

    pub fn definition_line(&self) -> String {
        match self.definition() {
            Some((part_of_speech, text)) => format!("Definition [{part_of_speech}]: {text}"),
            None => Self::NO_DEFINITION.into(),
        }
    }

    pub const NO_DEFINITION: &'static str = "The game provides no definition for this word.";

    pub fn effect_lines(&self) -> Vec<String> {
        let u = &self.unit;
        let mut lines = Vec::new();
        for s in &u.specials {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.extend(effects::details(&s.name, &s.value.to_string()));
        }
        for d in &u.deltas {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.extend(effects::details(
                &d.stat,
                &format!("{} ({})", d.value, d.op),
            ));
        }
        if !u.harvest_resources.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(format!("Harvest Resources: {}", resource_text(u)));
            lines.push("Extracts these resources from nearby eligible nodes.".into());
        }
        lines
    }

    pub fn letter_stats(&self) -> [(&'static str, String); 2] {
        [
            ("Letter score", self.unit.scrabble.to_string()),
            ("Budget", self.unit.budget.to_string()),
        ]
    }

    pub fn unit_stats(&self) -> Vec<(&'static str, String)> {
        let u = &self.unit;
        let number = |value: Option<f64>| value.map(|n| n.to_string());
        let targeting = u.targeting.as_deref().map(|target| {
            if target == "nearest" {
                "Nearest"
            } else {
                target
            }
            .to_owned()
        });
        [
            ("Damage", number(u.damage)),
            ("Range", number(u.range)),
            ("Attack interval", number(u.attack_interval)),
            ("Targeting", targeting),
            ("Health", number(u.health)),
            ("Armor", number(u.armor)),
            ("Harvest amount", number(u.harvest_amount)),
            ("Harvest interval", number(u.harvest_interval)),
            ("Harvest range", number(u.harvest_range)),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
    }
}

fn resource_text(unit: &Unit) -> String {
    unit.harvest_resources
        .iter()
        .map(|name| match name.as_str() {
            "wood" => "Wood",
            "ore" => "Ore",
            "crystal" => "Crystal",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

pub struct Catalog(Vec<Entry>);

impl Catalog {
    pub fn load(dir: &Path) -> Result<Self> {
        let blacklist_path = dir.join("blacklist.txt");
        let blacklist = fs::read_to_string(&blacklist_path)
            .with_context(|| format!("Could not read {}", blacklist_path.display()))?;
        let blacklist = blacklist
            .trim_start_matches('\u{feff}')
            .lines()
            .map(|s| s.trim().to_ascii_lowercase())
            .collect();
        Self::from_data(
            read_json(&dir.join("units.json"))?,
            read_json(&dir.join("definitions.json"))?,
            &blacklist,
        )
    }

    fn from_data(
        units: UnitsFile,
        defs: DefinitionsFile,
        blacklist: &HashSet<String>,
    ) -> Result<Self> {
        let mut definitions: HashMap<_, _> = HashMap::with_capacity(defs.defs.len());
        for def in defs.defs {
            let word = def.w.clone();
            ensure!(
                definitions.insert(word.clone(), def).is_none(),
                "Duplicate game definition: {word}"
            );
        }
        let mut entries = Vec::with_capacity(units.units.len());
        for unit in units.units {
            if blacklist.contains(&unit.word) {
                continue;
            }
            ensure!(
                !unit.word.is_empty() && unit.word.bytes().all(|b| b.is_ascii_lowercase()),
                "Invalid word in the game catalog: {}",
                unit.word
            );
            let mut counts = [0u8; 26];
            for byte in unit.word.bytes() {
                let count = &mut counts[(byte - b'a') as usize];
                *count = count
                    .checked_add(1)
                    .context("Game word contains too many copies of one letter")?;
            }
            entries.push(Entry {
                definition: definitions.remove(&unit.word),
                unit,
                counts,
            });
        }
        entries.sort_unstable_by(|a, b| a.word().cmp(b.word()));
        for pair in entries.windows(2) {
            ensure!(
                pair[0].word() != pair[1].word(),
                "Duplicate word in the game catalog: {}",
                pair[0].word()
            );
        }
        // Stable sorting keeps alphabetical order within each equal-length group.
        entries.sort_by_key(|entry| (entry.kind(), Reverse(entry.word().len())));
        ensure!(
            !entries.is_empty(),
            "The game catalog contains no usable words"
        );
        Ok(Self(entries))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn search(&self, rack: &Rack) -> Vec<&Entry> {
        if rack.letters().is_empty() {
            return Vec::new();
        }
        self.0.iter().filter(|entry| rack.fits(entry)).collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{from_value, json};

    pub(crate) fn words_fixture(words: &[&str]) -> Catalog {
        let units: Vec<_> = words
            .iter()
            .map(|word| json!({"word": word, "kind": "TOWER", "budget": 1, "scrabble": 2}))
            .collect();
        Catalog::from_data(
            from_value(json!({"units": units})).unwrap(),
            DefinitionsFile { defs: Vec::new() },
            &HashSet::new(),
        )
        .unwrap()
    }

    pub(crate) fn fixture() -> Catalog {
        let units = [
            ("it", "TOWER"),
            ("tint", "TOWER"),
            ("tin", "TOWER"),
            ("tit", "TOWER"),
            ("tie", "MODIFIER_ACTION"),
            ("tini", "MODIFIER_QUALITY"),
            ("net", "HARVESTER"),
            ("tent", "TOWER"),
            ("intention", "TOWER"),
        ]
        .map(|(word, kind)| json!({"word": word, "kind": kind, "budget": 1, "scrabble": 2}));
        Catalog::from_data(
            from_value(json!({"units": units})).unwrap(),
            from_value(json!({"defs": [{"w": "tin", "p": "noun", "d": "A metal."}]})).unwrap(),
            &HashSet::from(["tit".into()]),
        )
        .unwrap()
    }

    pub(crate) fn detailed_word_fixture() -> Catalog {
        Catalog::from_data(
            from_value(json!({"units": [{
                "word": "kali", "kind": "TOWER", "scrabble": 8, "budget": 33.6,
                "damage": 18.6, "range": 4, "attackInterval": 1, "targeting": "nearest",
                "health": 100, "armor": 1, "specials": [{"name": "crit", "value": 53.76}]
            }]}))
            .unwrap(),
            from_value(
                json!({"defs": [{"w": "kali", "p": "noun", "d": "The prickly glasswort."}]}),
            )
            .unwrap(),
            &HashSet::new(),
        )
        .unwrap()
    }

    #[test]
    fn subset_matching_counts_repeats_and_keeps_game_group_order() {
        let catalog = fixture();
        let rack = Rack::parse("I n t O n I i t y E\n").unwrap();
        assert_eq!(rack.letters(), "INTONIITYE");
        let hits = catalog.search(&rack);
        assert_eq!(
            hits.iter().map(|hit| hit.word()).collect::<Vec<_>>(),
            ["tent", "tint", "tin", "it", "net", "tie", "tini"]
        );
        assert!(
            !catalog
                .search(&Rack::parse("TIN").unwrap())
                .iter()
                .any(|entry| entry.word() == "tint")
        );
        assert!(hits[2].definition_line().contains("A metal."));
        assert!(hits[0].definition_line().contains("no definition"));
    }

    #[test]
    fn consuming_a_word_keeps_remaining_letter_order_and_counts() {
        let catalog = fixture();
        let rack = Rack::parse("T I E N T N I T").unwrap();
        let tint = catalog
            .search(&rack)
            .into_iter()
            .find(|entry| entry.word() == "tint")
            .unwrap();
        let remaining = rack.consume(tint).unwrap();
        assert_eq!(remaining.letters(), "ENIT");
        assert_eq!(remaining.counts(), Rack::parse("ENIT").unwrap().counts());
        assert!(remaining.consume(tint).is_none());
        assert_eq!(remaining.letters(), "ENIT");
        assert!(
            Rack::parse("TINT")
                .unwrap()
                .consume(tint)
                .unwrap()
                .letters()
                .is_empty()
        );
    }

    #[test]
    fn initial_filter_uses_first_letters_only_and_deduplicates() {
        let catalog = fixture();
        let words = catalog.search(&Rack::parse("TINTNET").unwrap());
        let initials = Initials::parse("n T n").unwrap();
        assert_eq!(initials.letters(), "NT");
        assert!(
            words
                .iter()
                .any(|entry| entry.word() == "it" && !initials.matches(entry))
        );
        assert!(
            words
                .iter()
                .any(|entry| entry.word() == "net" && initials.matches(entry))
        );
        assert!(
            words
                .iter()
                .any(|entry| entry.word() == "tint" && initials.matches(entry))
        );
        assert!(Initials::parse("T?").is_err());
    }

    #[test]
    fn empty_and_invalid_input_are_not_wildcards() {
        assert!(fixture().search(&Rack::parse("  ").unwrap()).is_empty());
        assert!(Rack::parse("TI?N").is_err());
        assert!(Rack::parse("ＴＩＮ").is_err());
    }
}
