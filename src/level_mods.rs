use crate::catalog::Entry;

#[derive(Clone, Copy)]
pub enum Rule {
    MinLength,
    MinPoints,
    ValuableLetter,
    TwoValuableLetters,
    RequiredLetter,
    RepeatLetter,
    NoRepeatLetter,
    StartVowel,
    EndVowel,
    StartConsonant,
    EndConsonant,
}

impl Rule {
    pub const ALL: [Self; 11] = [
        Self::MinLength,
        Self::MinPoints,
        Self::ValuableLetter,
        Self::TwoValuableLetters,
        Self::RequiredLetter,
        Self::RepeatLetter,
        Self::NoRepeatLetter,
        Self::StartVowel,
        Self::EndVowel,
        Self::StartConsonant,
        Self::EndConsonant,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MinLength => "Minimum word length",
            Self::MinPoints => "Minimum total letter points",
            Self::ValuableLetter => "Need one letter worth this many points",
            Self::TwoValuableLetters => "Need two letters worth 2+ points each",
            Self::RequiredLetter => "Must include this letter",
            Self::RepeatLetter => "Must use the same letter twice",
            Self::NoRepeatLetter => "Cannot repeat a letter",
            Self::StartVowel => "Must start with a vowel",
            Self::EndVowel => "Must end with a vowel",
            Self::StartConsonant => "Must start with a consonant",
            Self::EndConsonant => "Must end with a consonant",
        }
    }

    fn values(self) -> &'static [u8] {
        match self {
            Self::MinLength => &[3, 4, 5, 6],
            Self::MinPoints => &[6, 7, 8, 9, 10, 11],
            Self::ValuableLetter => &[2, 3],
            Self::RequiredLetter => b"AEIOULNSTR",
            _ => &[],
        }
    }

    fn accepts(self, entry: &Entry, value: u8) -> bool {
        let word = entry.word().as_bytes();
        let counts = entry.counts();
        let vowels = b"aeiou";
        match self {
            Self::MinLength => word.len() >= usize::from(value),
            Self::MinPoints => {
                word.iter().map(|&b| u16::from(points(b))).sum::<u16>() >= u16::from(value)
            }
            Self::ValuableLetter => word.iter().any(|&b| points(b) >= value),
            Self::TwoValuableLetters => word.iter().filter(|&&b| points(b) >= 2).count() >= 2,
            Self::RequiredLetter => word.contains(&value.to_ascii_lowercase()),
            Self::RepeatLetter => counts.iter().any(|&n| n >= 2),
            Self::NoRepeatLetter => counts.iter().all(|&n| n <= 1),
            // The game accepts Y for either requirement at either end of the word.
            Self::StartVowel => vowels.contains(&word[0]) || word[0] == b'y',
            Self::EndVowel => vowels.contains(word.last().unwrap()) || word.ends_with(b"y"),
            Self::StartConsonant => !vowels.contains(&word[0]),
            Self::EndConsonant => !vowels.contains(word.last().unwrap()),
        }
    }
}

fn points(lowercase: u8) -> u8 {
    const POINTS: [u8; 26] = [
        1, 3, 3, 2, 1, 4, 2, 4, 1, 8, 5, 1, 3, 1, 1, 3, 10, 1, 1, 1, 1, 4, 4, 8, 4, 10,
    ];
    POINTS[usize::from(lowercase - b'a')]
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Setting {
    enabled: bool,
    value_index: usize,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct LevelMods([Setting; Rule::ALL.len()]);

impl LevelMods {
    pub fn enabled(&self, index: usize) -> bool {
        self.0[index].enabled
    }

    pub fn count(&self) -> usize {
        self.0.iter().filter(|setting| setting.enabled).count()
    }

    pub fn toggle(&mut self, index: usize) {
        self.0[index].enabled = !self.enabled(index);
    }

    pub fn adjust(&mut self, index: usize, delta: isize) {
        let len = Rule::ALL[index].values().len();
        if len != 0 {
            let setting = &mut self.0[index];
            setting.value_index =
                (setting.value_index as isize + delta).rem_euclid(len as isize) as usize;
            setting.enabled = true;
        }
    }

    pub fn value_label(&self, index: usize) -> Option<String> {
        let rule = Rule::ALL[index];
        let &value = rule.values().get(self.0[index].value_index)?;
        Some(match rule {
            Rule::RequiredLetter => char::from(value).to_string(),
            _ => value.to_string(),
        })
    }

    pub fn matches(&self, entry: &Entry) -> bool {
        if self.count() == 0 {
            return true;
        }
        // Normal in-level submission has a three-letter floor even without a length mod.
        entry.word().len() >= 3
            && Rule::ALL.into_iter().zip(self.0).all(|(rule, setting)| {
                !setting.enabled
                    || rule.accepts(
                        entry,
                        rule.values().get(setting.value_index).copied().unwrap_or(0),
                    )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_match_the_game_and_repeat_counts_nonadjacent_tiles() {
        assert_eq!(
            b"abcdefghijklmnopqrstuvwxyz".map(points),
            [
                1, 3, 3, 2, 1, 4, 2, 4, 1, 8, 5, 1, 3, 1, 1, 3, 10, 1, 1, 1, 1, 4, 4, 8, 4, 10
            ]
        );
        let catalog = crate::catalog::tests::fixture();
        use crate::catalog::Rack;
        let results = catalog.search(&Rack::parse("TINT").unwrap());
        let tint = results
            .iter()
            .copied()
            .find(|entry| entry.word() == "tint")
            .unwrap();
        assert!(Rule::RepeatLetter.accepts(tint, 0));
        assert!(!Rule::NoRepeatLetter.accepts(tint, 0));
        assert!(Rule::MinLength.accepts(tint, 4));
        assert!(!Rule::MinLength.accepts(tint, 5));
        assert!(Rule::RequiredLetter.accepts(tint, b'T'));
        assert!(!Rule::RequiredLetter.accepts(tint, b'E'));
        assert!(Rule::MinPoints.accepts(tint, 4));
        assert!(!Rule::MinPoints.accepts(tint, 6));
    }

    #[test]
    fn y_matches_both_end_rules_and_point_thresholds_are_inclusive() {
        let catalog = crate::catalog::tests::words_fixture(&["yummy", "edge"]);
        use crate::catalog::Rack;
        let results = catalog.search(&Rack::parse("YUMMYEDGE").unwrap());
        let yummy = results
            .iter()
            .copied()
            .find(|e| e.word() == "yummy")
            .unwrap();
        let edge = results
            .iter()
            .copied()
            .find(|e| e.word() == "edge")
            .unwrap();
        for rule in [
            Rule::StartVowel,
            Rule::EndVowel,
            Rule::StartConsonant,
            Rule::EndConsonant,
        ] {
            assert!(rule.accepts(yummy, 0));
        }
        assert!(Rule::StartVowel.accepts(edge, 0));
        assert!(!Rule::StartConsonant.accepts(edge, 0));
        assert!(Rule::ValuableLetter.accepts(edge, 2));
        assert!(!Rule::ValuableLetter.accepts(edge, 3));
        assert!(Rule::TwoValuableLetters.accepts(edge, 0));
    }
}
