//! Mean accuracy with a bootstrap confidence interval (spec 00, Decision 00.6; How, answer 3).
//! Item 03 uses the same function (its Decision 03.3).

/// The bootstrap's seed.
pub const BOOTSTRAP_SEED: u64 = 20_261_222;
/// The bootstrap's number of resamples.
pub const BOOTSTRAP_RESAMPLES: usize = 10_000;

/// SplitMix64: a fixed generator, so the sequence never changes with a crate upgrade.
#[derive(Debug, Clone)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    /// A generator starting from `seed`.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A uniform index below `n` (multiply-shift); `n` must be at least 1.
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

/// A mean with its 95 % confidence interval, all as fractions in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    /// The mean over all replies.
    pub mean: f64,
    /// The lower bound.
    pub lower: f64,
    /// The upper bound.
    pub upper: f64,
}

/// Mean accuracy and its 95 % bootstrap interval over questions × runs.
///
/// `correct[q][r]` is whether run `r` of question `q` was correct. Each resample draws as many
/// questions as there are, with replacement, then for each drawn question its runs with
/// replacement; its value is the mean of the drawn replies. The bounds are order statistics of
/// the sorted resample means: with 10,000 resamples the 250th from the bottom and the 250th from
/// the top (1-based ranks 250 and 9,751).
pub fn bootstrap_ci(correct: &[Vec<bool>], resamples: usize, seed: u64) -> Interval {
    let total: usize = correct.iter().map(Vec::len).sum();
    let hits: usize = correct.iter().flatten().filter(|c| **c).count();
    if total == 0 || resamples == 0 {
        return Interval {
            mean: 0.0,
            lower: 0.0,
            upper: 0.0,
        };
    }
    let mean = hits as f64 / total as f64;
    let mut rng = SplitMix64::new(seed);
    let mut means = Vec::with_capacity(resamples);
    for _ in 0..resamples {
        let mut drawn = 0usize;
        let mut drawn_hits = 0usize;
        for _ in 0..correct.len() {
            let runs = &correct[rng.below(correct.len())];
            for _ in 0..runs.len() {
                drawn += 1;
                if runs[rng.below(runs.len())] {
                    drawn_hits += 1;
                }
            }
        }
        means.push(if drawn == 0 {
            0.0
        } else {
            drawn_hits as f64 / drawn as f64
        });
    }
    means.sort_by(f64::total_cmp);
    // 2.5 % in each tail: k = 250 for 10,000 resamples.
    let k = (resamples * 25 / 1000).max(1);
    Interval {
        mean,
        lower: means[k - 1],
        upper: means[resamples - k],
    }
}

/// Whether two intervals overlap (spec 03, plan decision D7): `a.lower ≤ b.upper` and
/// `b.lower ≤ a.upper`. Touching endpoints count as overlap, so a difference is called real
/// only when the intervals are strictly apart (03.3).
pub fn intervals_overlap(a: Interval, b: Interval) -> bool {
    a.lower <= b.upper && b.lower <= a.upper
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn splitmix_first_value_is_fixed() {
        // Reference value of SplitMix64 seeded with 0.
        assert_eq!(SplitMix64::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn all_correct_or_none() {
        let all = vec![vec![true; 5]; 4];
        let ci = bootstrap_ci(&all, 1000, 1);
        assert_eq!((ci.mean, ci.lower, ci.upper), (1.0, 1.0, 1.0));
        let none = vec![vec![false; 5]; 4];
        assert_eq!(bootstrap_ci(&none, 1000, 1).upper, 0.0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]
        #[test]
        fn same_seed_same_interval_and_bounds_ordered(
            correct in prop::collection::vec(prop::collection::vec(any::<bool>(), 1..6), 1..12),
            seed in any::<u64>(),
        ) {
            let a = bootstrap_ci(&correct, 400, seed);
            let b = bootstrap_ci(&correct, 400, seed);
            prop_assert_eq!(a, b);
            prop_assert!(0.0 <= a.lower && a.lower <= a.upper && a.upper <= 1.0);
        }

        #[test]
        fn overlap_is_symmetric(
            a in 0.0f64..1.0, b in 0.0f64..1.0, c in 0.0f64..1.0, d in 0.0f64..1.0,
        ) {
            let x = Interval { mean: a.min(b), lower: a.min(b), upper: a.max(b) };
            let y = Interval { mean: c.min(d), lower: c.min(d), upper: c.max(d) };
            prop_assert_eq!(intervals_overlap(x, y), intervals_overlap(y, x));
            prop_assert!(intervals_overlap(x, x));
        }
    }
}
