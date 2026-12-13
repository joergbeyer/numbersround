//! Solvers and expression utilities for the Countdown Numbers Round puzzle.
//!
//! Given a multiset of positive integers and a target value, the goal is to combine
//! any subset of the starting numbers using `+`, `-`, `*`, and exact integer
//! division `/` (using each input at most once, with strictly positive integer
//! intermediate results) to hit the target.
//!
//! All solver implementations share the [`Solver`] trait and return solutions as
//! Reverse Polish Notation ([`Token`]) sequences.

pub mod expr;
pub mod puzzle;
pub mod solver;

pub use expr::{
    CanonExpr, Expr, Op, Token, canonical_key, deduplicate_solutions, eval_rpn, format_infix,
    verify_solution,
};
pub use puzzle::Puzzle;
pub use solver::{RpnNaiveSolver, RpnParSolver, RpnPrunedSolver, SubsetDpSolver};

/// Common interface implemented by all Numbers Round solvers.
pub trait Solver: Send + Sync {
    /// Short identifier used in CLI output and benchmark tables.
    fn name(&self) -> &'static str;

    /// Finds a single valid solution reaching `target` from `numbers`, or `None`
    /// if no solution exists.
    ///
    /// Solutions are returned as Reverse Polish Notation token sequences.
    fn solve_one(&self, numbers: &[i64], target: i64) -> Option<Vec<Token>>;

    /// Finds all solutions reaching `target` from `numbers`.
    ///
    /// Solvers may emit algebraically equivalent expressions depending on their
    /// pruning strategy; pass the result through [`deduplicate_solutions`] for a
    /// canonical set of distinct solutions.
    fn solve_all(&self, numbers: &[i64], target: i64) -> Vec<Vec<Token>>;
}
