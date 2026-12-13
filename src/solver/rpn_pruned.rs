//! Stage 2: RPN backtracking with duplicate, commutativity, identity, and associativity pruning.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Op, Solver, Token};

/// Pruned RPN backtracking solver with algebraic symmetry breaking.
///
/// Reduces the search space of [`crate::RpnNaiveSolver`] via four sound pruning rules:
/// 1. **Duplicate inputs:** sorts starting numbers and skips identical unused predecessors.
/// 2. **Commutativity:** enforces `lhs >= rhs` for `+` and `*`.
/// 3. **Identity operations:** forbids `* 1` and `/ 1` (also omitted from `solve_all`).
/// 4. **Associativity & precedence chains:** forces canonical left-associative forms for
///    `+`/`-` and `*`/`/` chains (see [`is_redundant`]).
///
/// Asymptotic worst-case complexity remains super-exponential (same tree-enumeration
/// family as `RpnNaiveSolver`, divided by symmetry and multiset-duplication factors),
/// with `O(n)` working memory.
pub struct RpnPrunedSolver;

impl Solver for RpnPrunedSolver {
    fn name(&self) -> &'static str {
        "rpn-pruned"
    }

    fn solve_one(&self, numbers: &[i64], target: i64) -> Option<Vec<Token>> {
        let mut sorted = numbers.to_vec();
        sorted.sort_unstable();
        let mut ctx = SearchContext::new(&sorted, target, true);
        ctx.search();
        ctx.into_solutions().into_iter().next()
    }

    fn solve_all(&self, numbers: &[i64], target: i64) -> Vec<Vec<Token>> {
        let mut sorted = numbers.to_vec();
        sorted.sort_unstable();
        let mut ctx = SearchContext::new(&sorted, target, false);
        ctx.search();
        ctx.into_solutions()
    }
}

/// Value on the RPN evaluation stack together with the operator that produced it.
///
/// Tracking `last_op` (`None` for raw input literals) lets [`is_redundant`] detect
/// non-canonical associative chains in O(1) without inspecting the token history.
#[derive(Copy, Clone)]
struct StackItem {
    value: i64,
    last_op: Option<Op>,
}

pub(super) struct SearchContext<'a> {
    numbers: &'a [i64],
    target: i64,
    stop_after_first: bool,
    cancel: Option<&'a AtomicBool>,
    used: Vec<bool>,
    stack: Vec<StackItem>,
    tokens: Vec<Token>,
    solutions: Vec<Vec<Token>>,
}

impl<'a> SearchContext<'a> {
    pub(super) fn new(numbers: &'a [i64], target: i64, stop_after_first: bool) -> Self {
        let n = numbers.len();
        Self {
            numbers,
            target,
            stop_after_first,
            cancel: None,
            used: vec![false; n],
            stack: Vec::with_capacity(n),
            tokens: Vec::with_capacity(2 * n),
            solutions: Vec::new(),
        }
    }

    /// Initializes a search rooted at a fixed 2-number RPN prefix `(first, second)`.
    pub(super) fn from_pair(
        numbers: &'a [i64],
        target: i64,
        first: usize,
        second: usize,
        stop_after_first: bool,
        cancel: Option<&'a AtomicBool>,
    ) -> Self {
        let mut ctx = Self::new(numbers, target, stop_after_first);
        ctx.cancel = cancel;
        ctx.used[first] = true;
        ctx.used[second] = true;
        ctx.stack.push(StackItem {
            value: numbers[first],
            last_op: None,
        });
        ctx.stack.push(StackItem {
            value: numbers[second],
            last_op: None,
        });
        ctx.tokens.push(Token::Num(numbers[first]));
        ctx.tokens.push(Token::Num(numbers[second]));
        ctx
    }

    pub(super) fn into_solutions(self) -> Vec<Vec<Token>> {
        self.solutions
    }

    #[inline]
    fn should_stop(&self) -> bool {
        self.stop_after_first
            && (!self.solutions.is_empty()
                || self.cancel.is_some_and(|f| f.load(Ordering::Relaxed)))
    }

    /// DFS over pruned RPN prefixes (push an unused number, or reduce top two stack items).
    pub(super) fn search(&mut self) {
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
        if self.stack.len() == 1 && self.stack[0].value == self.target {
            self.solutions.push(self.tokens.clone());
            if self.stop_after_first
                && let Some(flag) = self.cancel
            {
                flag.store(true, Ordering::Relaxed);
            }
        }
    }

    fn try_push_numbers(&mut self) {
        for i in 0..self.numbers.len() {
            if self.used[i] || self.is_duplicate_choice(i) {
                continue;
            }

            let num = self.numbers[i];
            self.used[i] = true;
            self.stack.push(StackItem {
                value: num,
                last_op: None,
            });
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

    /// Skips a duplicate starting number while an identical predecessor is still unused,
    /// ensuring identical values are consumed in strictly increasing index order.
    fn is_duplicate_choice(&self, i: usize) -> bool {
        i > 0 && self.numbers[i] == self.numbers[i - 1] && !self.used[i - 1]
    }

    fn try_apply_operators(&mut self) {
        if self.stack.len() < 2 {
            return;
        }

        // RPN is LIFO: for `lhs rhs op`, `rhs` was pushed last and sits on top of the stack.
        let rhs = self.stack.pop().unwrap();
        let lhs = self.stack.pop().unwrap();

        for op in Op::ALL {
            if is_redundant(op, lhs, rhs) {
                continue;
            }
            if let Some(value) = op.apply(lhs.value, rhs.value) {
                self.stack.push(StackItem {
                    value,
                    last_op: Some(op),
                });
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

/// Returns `true` if `lhs op rhs` is redundant under our canonical normal form.
///
/// Every rejected form has a valid Countdown equivalent that is still explored:
/// - `a + b` with `a < b` -> `b + a` (commutativity)
/// - `(a - b) + c` -> `(a + c) - b` (valid since `a > b` and `c > 0` imply `a + c > b`)
/// - `a + (b + c)` / `a + (b - c)` -> `(a + b) + c` / `(a + b) - c`
/// - `a - (b + c)` / `a - (b - c)` -> `(a - b) - c` / `(a + c) - b`
/// - `a * b` with `a < b`, or `a * 1`, or `a / 1` -> commuted or identity-free form
/// - `(a / b) * c` -> `(a * c) / b` (valid since `b | a` implies `b | (a * c)`)
/// - `a * (b * c)` / `a * (b / c)` -> `(a * b) * c` / `(a * b) / c`
/// - `a / (b * c)` / `a / (b / c)` -> `(a / b) / c` / `(a * c) / b`
fn is_redundant(op: Op, lhs: StackItem, rhs: StackItem) -> bool {
    match op {
        Op::Add => {
            lhs.value < rhs.value
                || matches!(lhs.last_op, Some(Op::Sub))
                || matches!(rhs.last_op, Some(Op::Add | Op::Sub))
        }
        Op::Sub => matches!(rhs.last_op, Some(Op::Add | Op::Sub)),
        Op::Mul => {
            lhs.value < rhs.value
                || rhs.value == 1
                || matches!(lhs.last_op, Some(Op::Div))
                || matches!(rhs.last_op, Some(Op::Mul | Op::Div))
        }
        Op::Div => rhs.value == 1 || matches!(rhs.last_op, Some(Op::Mul | Op::Div)),
    }
}
