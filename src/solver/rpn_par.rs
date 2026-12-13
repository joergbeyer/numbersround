//! Stage 3: Rayon-parallelized pruned RPN backtracking across 2-number prefixes.

use std::sync::atomic::AtomicBool;

use rayon::prelude::*;

use super::rpn_pruned::SearchContext;
use crate::{Solver, Token};

/// Parallel version of [`crate::RpnPrunedSolver`] using Rayon work-stealing.
///
/// Every RPN expression using at least two numbers must start by pushing two numbers
/// onto the stack. Partitioning the search by all duplicate-free ordered starting pairs
/// `(first, second)` yields up to `n * (n - 1)` disjoint subtrees that are explored in
/// parallel using the exact same pruning rules as `RpnPrunedSolver`.
///
/// Asymptotic work is identical to `RpnPrunedSolver`; wall-clock speedup scales with
/// available CPU cores up to the number of seed pairs. Working memory is `O(T * n)`
/// across `T` worker threads.
pub struct RpnParSolver;

impl Solver for RpnParSolver {
    fn name(&self) -> &'static str {
        "rpn-par"
    }

    fn solve_one(&self, numbers: &[i64], target: i64) -> Option<Vec<Token>> {
        let sorted = sorted_copy(numbers);
        if sorted.contains(&target) {
            return Some(vec![Token::Num(target)]);
        }

        // Monotonic cancellation flag (`false -> true`); Relaxed ordering suffices
        // because the solution itself is returned directly via `find_map_any`.
        let found = AtomicBool::new(false);
        seed_pairs(&sorted).into_par_iter().find_map_any(|(i, j)| {
            let mut ctx = SearchContext::from_pair(&sorted, target, i, j, true, Some(&found));
            ctx.search();
            ctx.into_solutions().into_iter().next()
        })
    }

    fn solve_all(&self, numbers: &[i64], target: i64) -> Vec<Vec<Token>> {
        let sorted = sorted_copy(numbers);
        let mut results = Vec::new();
        if sorted.contains(&target) {
            results.push(vec![Token::Num(target)]);
        }

        let parallel: Vec<Vec<Token>> = seed_pairs(&sorted)
            .into_par_iter()
            .flat_map(|(i, j)| {
                let mut ctx = SearchContext::from_pair(&sorted, target, i, j, false, None);
                ctx.search();
                ctx.into_solutions()
            })
            .collect();

        results.extend(parallel);
        results
    }
}

fn sorted_copy(numbers: &[i64]) -> Vec<i64> {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable();
    sorted
}

/// Generates all duplicate-free ordered starting pairs `(i, j)` for the first two stack entries.
///
/// Mirrors [`SearchContext`]'s duplicate-skipping rule: identical values are only chosen
/// in strictly increasing index order, so every multi-number subtree is visited once.
fn seed_pairs(sorted: &[i64]) -> Vec<(usize, usize)> {
    let n = sorted.len();
    let mut pairs = Vec::new();

    for i in 0..n {
        if i > 0 && sorted[i] == sorted[i - 1] {
            continue;
        }
        for j in 0..n {
            if j == i {
                continue;
            }
            if j > 0 && sorted[j] == sorted[j - 1] && (j - 1) != i {
                continue;
            }
            pairs.push((i, j));
        }
    }
    pairs
}
