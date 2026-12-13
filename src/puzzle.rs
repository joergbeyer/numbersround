//! Countdown Numbers Round puzzle definitions and upper-bound helpers.

use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};

/// Standard Countdown pool of large numbers (drawn without replacement).
pub const BIG_POOL: [i64; 4] = [25, 50, 75, 100];

/// Standard Countdown pool of small numbers (two copies of `1..=10`).
pub const SMALL_POOL: [i64; 20] = [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10];

/// A single Numbers Round puzzle instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    /// Available starting numbers (positive integers).
    pub numbers: Vec<i64>,
    /// Target value to reach.
    pub target: i64,
}

impl Puzzle {
    /// Creates a puzzle from explicit starting numbers and a target value.
    pub fn new(numbers: Vec<i64>, target: i64) -> Self {
        Self { numbers, target }
    }

    /// Generates a deterministic puzzle by drawing without replacement from
    /// [`BIG_POOL`] and [`SMALL_POOL`] and picking a target in `100..=999`.
    ///
    /// # Panics
    ///
    /// Panics if `big_count > BIG_POOL.len()` or `small_count > SMALL_POOL.len()`.
    pub fn generate(big_count: usize, small_count: usize, seed: u64) -> Self {
        assert!(
            big_count <= BIG_POOL.len(),
            "at most {} big numbers available",
            BIG_POOL.len()
        );
        assert!(
            small_count <= SMALL_POOL.len(),
            "at most {} small numbers available",
            SMALL_POOL.len()
        );

        let mut rng = StdRng::seed_from_u64(seed);
        let mut numbers = draw_from_pool(&BIG_POOL, big_count, &mut rng);
        numbers.extend(draw_from_pool(&SMALL_POOL, small_count, &mut rng));

        let target = rng.random_range(100..=999);
        Self { numbers, target }
    }

    /// Returns the largest positive integer reachable from this puzzle's numbers.
    pub fn max_reachable(&self) -> u128 {
        max_reachable(&self.numbers)
    }
}

fn draw_from_pool(pool: &[i64], count: usize, rng: &mut StdRng) -> Vec<i64> {
    pool.sample(rng, count).copied().collect()
}

/// Computes the largest integer reachable from positive `numbers` using `+` and `*`.
///
/// Strategy for `1`s:
/// 1. Upgrade any `2` to `3` via `2 + 1` (factor 1.5 per `1`, strictly optimal).
/// 2. Group remaining `1`s into `3`s and `2`s (preferring `2 * 2` over `3 + 1`).
/// 3. If a single `1` remains, add it to the smallest factor `>= 3`.
///
/// Non-positive entries are ignored. Saturates at [`u128::MAX`] on overflow.
pub fn max_reachable(numbers: &[i64]) -> u128 {
    let mut ones = numbers.iter().filter(|&&n| n == 1).count();
    let mut factors: Vec<u128> = numbers
        .iter()
        .filter(|&&n| n > 1)
        .map(|&n| n as u128)
        .collect();
    factors.sort_unstable();

    // 1. Turning a 2 into a 3 yields a 1.5x factor per 1, beating all other uses.
    for f in &mut factors {
        if *f == 2 && ones > 0 {
            *f = 3;
            ones -= 1;
        } else {
            break;
        }
    }

    // 2. Group remaining 1s into multiplicative factors of 3 and 2.
    if ones >= 2 {
        while ones > 4 || ones == 3 {
            factors.push(3);
            ones -= 3;
        }
        while ones >= 2 {
            factors.push(2);
            ones -= 2;
        }
    }

    // 3. A single leftover 1 is best added to the smallest existing factor.
    if ones == 1 {
        if let Some(smallest) = factors.first_mut() {
            *smallest += 1;
        } else {
            return 1;
        }
    }

    if factors.is_empty() {
        return 0;
    }

    factors
        .into_iter()
        .fold(1u128, |acc, x| acc.saturating_mul(x))
}
