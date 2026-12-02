use crate::catalog::{Entry, Initials, Rack};

const MAX_RESULTS: usize = 100;
const MAX_STEPS: usize = 300_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitOrder {
    #[default]
    FewestFirst,
    MostFirst,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchEnd {
    #[default]
    Complete,
    ResultLimit,
    WorkLimit,
}

impl SearchEnd {
    pub fn notice(self) -> Option<&'static str> {
        match self {
            Self::Complete => None,
            Self::ResultLimit => Some("Showing the first 100 combinations"),
            Self::WorkLimit => Some("Search limit reached. Results may be incomplete."),
        }
    }
}

#[derive(Default)]
pub struct Splits<'a> {
    pub groups: Vec<Vec<&'a Entry>>,
    pub end: SearchEnd,
}

impl<'a> Splits<'a> {
    pub fn search(
        rack: &Rack,
        candidates: &[&'a Entry],
        order: SplitOrder,
        initials: &Initials,
    ) -> Self {
        Self::search_with_limits(
            rack,
            candidates,
            order,
            initials.mask(),
            MAX_RESULTS,
            MAX_STEPS,
        )
    }

    fn search_with_limits(
        rack: &Rack,
        candidates: &[&'a Entry],
        order: SplitOrder,
        required_initials: u32,
        limit: usize,
        mut steps: usize,
    ) -> Self {
        let mut result = Self::default();
        let tiles = rack.letters().len();
        if candidates.len() < 2 || tiles == 0 {
            return result;
        }

        let mut words = candidates.to_vec();
        words.sort_unstable_by(|a, b| {
            b.word()
                .len()
                .cmp(&a.word().len())
                .then_with(|| a.word().cmp(b.word()))
        });
        let max_len = words[0].word().len();
        let min_len = words[words.len() - 1].word().len();
        let min_words = tiles
            .div_ceil(max_len)
            .max(2)
            .max(required_initials.count_ones() as usize);
        let max_words = (tiles / min_len).min(words.len());
        if min_words > max_words {
            return result;
        }

        let mut buckets: [Vec<usize>; 26] = Default::default();
        let mut available_initials = 0;
        for (index, word) in words.iter().enumerate() {
            available_initials |= word.initial_bit();
            for (letter, &count) in word.counts().iter().enumerate() {
                if count != 0 {
                    buckets[letter].push(index);
                }
            }
        }
        let rack_counts = rack.counts();
        if required_initials & !available_initials != 0
            || rack_counts
                .iter()
                .enumerate()
                .any(|(letter, &count)| count != 0 && buckets[letter].is_empty())
        {
            return result;
        }
        // A static rarity order makes the next anchor deterministic and keeps it
        // unchanged until the current anchor is exhausted.
        let mut rarity = std::array::from_fn::<_, 26, _>(|i| i);
        rarity.sort_unstable_by_key(|&i| (buckets[i].len(), i));
        let anchor =
            |counts: &[usize; 26]| rarity.iter().copied().find(|&letter| counts[letter] != 0);
        let first = anchor(&rack_counts).expect("nonempty rack");

        let mut stack = Vec::new();
        let mut used = Vec::new();
        // Traverse the requested word-count tiers before applying either limit.
        for offset in 0..=max_words - min_words {
            let size = match order {
                SplitOrder::FewestFirst => min_words + offset,
                SplitOrder::MostFirst => max_words - offset,
            };
            stack.push(Node {
                counts: rack_counts,
                tiles,
                missing_initials: required_initials,
                letter: first,
                cursor: 0,
            });
            while let Some(node) = stack.last_mut() {
                if steps == 0 {
                    result.end = SearchEnd::WorkLimit;
                    return result;
                }
                steps -= 1;
                let Some(&index) = buckets[node.letter].get(node.cursor) else {
                    stack.pop();
                    used.pop();
                    continue;
                };
                node.cursor += 1;
                let word = words[index];
                let Some(remaining) = node.tiles.checked_sub(word.word().len()) else {
                    continue;
                };
                let slots = size - used.len() - 1;
                let missing_initials = node.missing_initials & !word.initial_bit();
                // A remaining word can satisfy only one initial. At a complete
                // solution there are zero slots, so unmatched groups never use the result limit.
                if missing_initials.count_ones() as usize > slots
                    || remaining < slots.saturating_mul(min_len)
                    || remaining > slots.saturating_mul(max_len)
                {
                    continue;
                }
                let Some(counts) = subtract(node.counts, word.counts()) else {
                    continue;
                };
                if missing_initials != 0
                    && counts
                        .iter()
                        .enumerate()
                        .any(|(i, &count)| count == 0 && missing_initials & (1 << i) != 0)
                {
                    continue;
                }
                if let Some(letter) = anchor(&counts) {
                    // Within a single anchor, choose words in increasing index order.
                    // Across anchors, every earlier word contained a letter that is
                    // now gone, so it cannot appear again. Each unordered solution
                    // therefore has exactly one traversal and no repeated spelling.
                    let cursor = if letter == node.letter {
                        node.cursor
                    } else {
                        0
                    };
                    used.push(index);
                    stack.push(Node {
                        counts,
                        tiles: remaining,
                        missing_initials,
                        letter,
                        cursor,
                    });
                } else {
                    if result.groups.len() == limit {
                        result.end = SearchEnd::ResultLimit;
                        return result;
                    }
                    let mut indices = used.clone();
                    indices.push(index);
                    indices.sort_unstable();
                    result
                        .groups
                        .push(indices.into_iter().map(|i| words[i]).collect());
                }
            }
        }
        result
    }
}

struct Node {
    counts: [usize; 26],
    tiles: usize,
    missing_initials: u32,
    letter: usize,
    cursor: usize,
}

fn subtract(mut available: [usize; 26], needed: &[u8; 26]) -> Option<[usize; 26]> {
    for (have, &need) in available.iter_mut().zip(needed) {
        *have = have.checked_sub(usize::from(need))?;
    }
    Some(available)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::catalog::tests::words_fixture;

    #[test]
    fn exact_groups_match_brute_force_including_shared_letters() {
        let catalog = words_fixture(&[
            "aa", "ab", "aab", "ac", "ba", "bc", "bb", "cc", "cba", "aabbcc",
        ]);
        for text in ["aabbcc", "aaaabb", "aaabbbbcc", "aazz", "aab", ""] {
            let rack = Rack::parse(text).unwrap();
            let candidates = catalog.search(&rack);
            let result = Splits::search(
                &rack,
                &candidates,
                SplitOrder::FewestFirst,
                &Initials::default(),
            );
            assert_eq!(result.end, SearchEnd::Complete);
            let actual: BTreeSet<_> = result
                .groups
                .iter()
                .map(|group| {
                    let mut words: Vec<_> = group.iter().map(|entry| entry.word()).collect();
                    words.sort_unstable();
                    words
                })
                .collect();
            let expected: BTreeSet<_> = (0u32..1 << candidates.len())
                .filter(|mask| mask.count_ones() >= 2)
                .filter_map(|mask| {
                    let mut left = rack.counts();
                    let mut words = Vec::new();
                    for (i, entry) in candidates.iter().enumerate() {
                        if mask & (1 << i) != 0 {
                            left = subtract(left, entry.counts())?;
                            words.push(entry.word());
                        }
                    }
                    words.sort_unstable();
                    left.iter().all(|&n| n == 0).then_some(words)
                })
                .collect();
            assert_eq!(
                actual.len(),
                result.groups.len(),
                "duplicate groups for {text}"
            );
            assert_eq!(actual, expected, "{text}");
            assert!(result.groups.windows(2).all(|g| g[0].len() <= g[1].len()));
        }
    }

    #[test]
    fn uncapped_word_count_does_not_reuse_words_or_allow_leftovers() {
        let catalog = words_fixture(&["ab", "cd", "ef", "gh", "ij"]);
        for (text, expected) in [
            ("abcdefghij", 1),
            ("abcdefghija", 0),
            ("abab", 0),
            ("ab", 0),
        ] {
            let rack = Rack::parse(text).unwrap();
            let result = Splits::search(
                &rack,
                &catalog.search(&rack),
                SplitOrder::FewestFirst,
                &Initials::default(),
            );
            assert_eq!(result.groups.len(), expected);
            if expected != 0 {
                assert_eq!(result.groups[0].len(), 5);
            }
        }
    }

    #[test]
    fn ordering_applies_before_the_result_limit() {
        let catalog = words_fixture(&["abcd", "ef", "ab", "cd"]);
        let rack = Rack::parse("abcdef").unwrap();
        let candidates = catalog.search(&rack);
        for (order, sizes) in [
            (SplitOrder::FewestFirst, [2, 3]),
            (SplitOrder::MostFirst, [3, 2]),
        ] {
            let all = Splits::search(&rack, &candidates, order, &Initials::default());
            assert_eq!(all.groups.iter().map(Vec::len).collect::<Vec<_>>(), sizes);
            let capped = Splits::search_with_limits(&rack, &candidates, order, 0, 1, MAX_STEPS);
            assert_eq!(capped.end, SearchEnd::ResultLimit);
            assert_eq!(capped.groups[0].len(), sizes[0]);
        }
    }

    #[test]
    fn initial_filter_requires_all_initials_and_keeps_other_words() {
        let catalog = words_fixture(&["abcd", "ef", "ab", "cd"]);
        let rack = Rack::parse("abcdef").unwrap();
        let candidates = catalog.search(&rack);
        let initials = Initials::parse("a C a").unwrap();
        let result = Splits::search_with_limits(
            &rack,
            &candidates,
            SplitOrder::FewestFirst,
            initials.mask(),
            1,
            MAX_STEPS,
        );
        assert_eq!(result.end, SearchEnd::Complete);
        let [group] = result.groups.as_slice() else {
            panic!("expected exactly one matching group")
        };
        assert!(
            group
                .iter()
                .map(|entry| entry.word())
                .eq(["ab", "cd", "ef"])
        );
        let impossible = Initials::parse("F").unwrap();
        let result = Splits::search(&rack, &candidates, SplitOrder::MostFirst, &impossible);
        assert!(result.groups.is_empty());
        assert_eq!(result.end, SearchEnd::Complete);
    }

    #[test]
    fn truncation_and_incomplete_search_are_distinct_from_no_solution() {
        let catalog = words_fixture(&["ab", "ac", "bd", "cd"]);
        let rack = Rack::parse("abcd").unwrap();
        let words = catalog.search(&rack);
        let capped =
            Splits::search_with_limits(&rack, &words, SplitOrder::FewestFirst, 0, 1, MAX_STEPS);
        assert_eq!(capped.groups.len(), 1);
        assert_eq!(capped.end, SearchEnd::ResultLimit);
        let cut =
            Splits::search_with_limits(&rack, &words, SplitOrder::FewestFirst, 0, MAX_RESULTS, 0);
        assert!(cut.groups.is_empty());
        assert_eq!(cut.end, SearchEnd::WorkLimit);
    }
}
