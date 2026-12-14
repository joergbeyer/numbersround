//! Stage 1: unpruned Reverse Polish Notation (RPN) backtracking baseline.

use super::sorted_desc;
use crate::{Op, Solver, Token};

/// Unpruned RPN backtracking solver without symmetry breaking or duplicate elimination.
///
/// Explores all valid Reverse Polish Notation expressions over subsets of the input
/// numbers via depth-first search. Because every binary expression tree has a unique
/// RPN encoding, the upper bound on visited expressions for `n` inputs is
/// `O(n! * C_{n-1} * 4^{n-1}) = O(n! * 16^n / n^{3/2})` (where `C_{n-1}` is the
/// `(n-1)`-th Catalan number), pruned only by Countdown's validity rules (strictly
/// positive results and exact integer division). Working memory is `O(n)`.
///
/// Serves as the reference baseline for differential testing and speedup measurements.
pub struct RpnNaiveSolver;

impl Solver for RpnNaiveSolver {
    fn name(&self) -> &'static str {
        "rpn-naive"
    }

    fn solve_one(&self, numbers: &[i64], target: i64) -> Option<Vec<Token>> {
        let sorted = sorted_desc(numbers);
        let mut ctx = SearchContext::new(&sorted, target, true);
        ctx.search();
        ctx.solutions.into_iter().next()
    }

    fn solve_all(&self, numbers: &[i64], target: i64) -> Vec<Vec<Token>> {
        let sorted = sorted_desc(numbers);
        let mut ctx = SearchContext::new(&sorted, target, false);
        ctx.search();
        ctx.solutions
    }
}

struct SearchContext<'a> {
    numbers: &'a [i64],
    target: i64,
    stop_after_first: bool,
    used: Vec<bool>,
    stack: Vec<i64>,
    tokens: Vec<Token>,
    solutions: Vec<Vec<Token>>,
}

impl<'a> SearchContext<'a> {
    fn new(numbers: &'a [i64], target: i64, stop_after_first: bool) -> Self {
        let n = numbers.len();
        Self {
            numbers,
            target,
            stop_after_first,
            used: vec![false; n],
            stack: Vec::with_capacity(n),
            tokens: Vec::with_capacity(2 * n),
            solutions: Vec::new(),
        }
    }

    fn should_stop(&self) -> bool {
        self.stop_after_first && !self.solutions.is_empty()
    }

    /// DFS over valid RPN prefixes.
    ///
    /// At each step, the current `stack` holds the evaluated subexpressions built so far:
    /// - If `stack.len() == 1`, `tokens` forms a complete expression; record it if it hits `target`.
    /// - Branch 1 (`try_push_numbers`): push any unused input number onto the stack.
    /// - Branch 2 (`try_apply_operators`): if `stack.len() >= 2`, pop the top two values and
    ///   reduce them with each valid operator.
    fn search(&mut self) {
        if self.should_stop() {
            return;
        }

        self.record_if_target();
        if self.should_stop() {
            return;
        }

        self.try_push_numbers();
        if !self.should_stop() {
            self.try_apply_operators();
        }
    }

    fn record_if_target(&mut self) {
        if self.stack.len() == 1 && self.stack[0] == self.target {
            self.solutions.push(self.tokens.clone());
        }
    }

    fn try_push_numbers(&mut self) {
        for i in 0..self.numbers.len() {
            if self.used[i] {
                continue;
            }

            let num = self.numbers[i];
            self.used[i] = true;
            self.stack.push(num);
            self.tokens.push(Token::Num(num));

            self.search();

            self.tokens.pop();
            self.stack.pop();
            self.used[i] = false;

            if self.should_stop() {
                return;
            }
        }
    }

    fn try_apply_operators(&mut self) {
        if self.stack.len() < 2 {
            return;
        }

        // RPN is LIFO: for `lhs rhs op`, `rhs` was pushed last and sits on top of the stack.
        let rhs = self.stack.pop().unwrap();
        let lhs = self.stack.pop().unwrap();

        for op in Op::ALL {
            if let Some(result) = op.apply(lhs, rhs) {
                self.stack.push(result);
                self.tokens.push(Token::Operator(op));

                self.search();

                self.tokens.pop();
                self.stack.pop();

                if self.should_stop() {
                    break;
                }
            }
        }

        self.stack.push(lhs);
        self.stack.push(rhs);
    }
}
