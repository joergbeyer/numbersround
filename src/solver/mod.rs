//! Solver implementations for the Countdown Numbers Round puzzle.
//!
//! Arranged in order of increasing algorithmic sophistication:
//! 1. [`RpnNaiveSolver`]: unpruned RPN backtracking baseline.
//! 2. [`RpnPrunedSolver`]: RPN backtracking with algebraic and duplicate pruning.
//! 3. [`RpnParSolver`]: Rayon-parallelized pruned RPN backtracking.
//! 4. [`SubsetDpSolver`]: parallel bottom-up subset dynamic programming.

pub mod dp;
mod rpn_naive;
mod rpn_par;
mod rpn_pruned;

pub use dp::SubsetDpSolver;
pub use rpn_naive::RpnNaiveSolver;
pub use rpn_par::RpnParSolver;
pub use rpn_pruned::RpnPrunedSolver;

pub(crate) fn sorted_desc(numbers: &[i64]) -> Vec<i64> {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted
}
