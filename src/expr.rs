//! Expression representation, RPN evaluation, infix formatting, and algebraic canonicalization.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;

/// Arithmetic operators allowed in the Countdown Numbers Round.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    /// All four operators in fixed iteration order.
    pub const ALL: [Op; 4] = [Op::Add, Op::Sub, Op::Mul, Op::Div];

    /// Evaluates `lhs op rhs` under Countdown rules (strictly positive result, exact division).
    ///
    /// Assumes `lhs > 0` and `rhs > 0` (kept unchecked for solver hot loops).
    /// Returns `None` on overflow, non-positive subtraction results, or non-exact division.
    pub fn apply(self, lhs: i64, rhs: i64) -> Option<i64> {
        match self {
            Op::Add => lhs.checked_add(rhs),
            Op::Sub => (lhs > rhs).then(|| lhs - rhs),
            Op::Mul => lhs.checked_mul(rhs),
            Op::Div => (rhs > 0 && lhs % rhs == 0).then(|| lhs / rhs),
        }
    }

    /// Returns operator precedence (`1` for `+`/`-`, `2` for `*`/`/`).
    pub fn precedence(self) -> u8 {
        match self {
            Op::Add | Op::Sub => 1,
            Op::Mul | Op::Div => 2,
        }
    }

    /// Returns the single-character ASCII symbol for this operator.
    pub fn symbol(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '-',
            Op::Mul => '*',
            Op::Div => '/',
        }
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.symbol())
    }
}

/// A single token in a Reverse Polish Notation (RPN) expression.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    /// Positive integer literal drawn from the starting numbers.
    Num(i64),
    /// Binary arithmetic operator applied to the top two stack values.
    Operator(Op),
}

/// Computes the canonical algebraic key for a valid RPN token sequence.
pub fn canonical_key(tokens: &[Token]) -> Option<CanonExpr> {
    Some(CanonExpr::from_expr(&Expr::from_rpn(tokens)?))
}

/// Binary expression tree used for evaluation, infix formatting, and canonicalization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Num(i64),
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

impl Expr {
    /// Parses a Reverse Polish Notation token slice into an expression tree.
    ///
    /// Returns `None` if the token sequence is empty, underflows the stack, or leaves
    /// more than one value on the stack.
    pub fn from_rpn(tokens: &[Token]) -> Option<Self> {
        let mut stack = Vec::with_capacity(tokens.len());
        for &tok in tokens {
            match tok {
                Token::Num(n) => stack.push(Expr::Num(n)),
                Token::Operator(op) => {
                    let right = Box::new(stack.pop()?);
                    let left = Box::new(stack.pop()?);
                    stack.push(Expr::Binary { op, left, right });
                }
            }
        }
        (stack.len() == 1).then(|| stack.pop().unwrap())
    }

    /// Evaluates the expression tree under Countdown rules.
    ///
    /// Returns `None` if any leaf is non-positive or any intermediate operation is invalid.
    pub fn eval(&self) -> Option<i64> {
        match self {
            Expr::Num(n) => (*n > 0).then_some(*n),
            Expr::Binary { op, left, right } => op.apply(left.eval()?, right.eval()?),
        }
    }

    /// Formats the expression in standard infix notation with minimal parentheses.
    pub fn format_infix(&self) -> String {
        match self {
            Expr::Num(n) => n.to_string(),
            Expr::Binary { op, left, right } => {
                let lhs = format_child(left, *op, false);
                let rhs = format_child(right, *op, true);
                format!("{lhs} {op} {rhs}")
            }
        }
    }
}

fn format_child(child: &Expr, parent_op: Op, is_right: bool) -> String {
    let text = child.format_infix();
    if needs_parens(child, parent_op, is_right) {
        format!("({text})")
    } else {
        text
    }
}

fn needs_parens(child: &Expr, parent_op: Op, is_right: bool) -> bool {
    let Expr::Binary { op: child_op, .. } = child else {
        return false;
    };
    let child_prec = child_op.precedence();
    let parent_prec = parent_op.precedence();

    child_prec < parent_prec
        || (child_prec == parent_prec && is_right && matches!(parent_op, Op::Sub | Op::Div))
}

/// Canonical normal form for deduplicating equivalent expressions.
///
/// Flattens associative `+`/`-` chains into sorted positive/negative operand lists
/// and `*`/`/` chains into sorted numerator/denominator operand lists. Does not apply
/// distributivity or identity cancellation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonExpr {
    Num(i64),
    Sum {
        pos: Vec<CanonExpr>,
        neg: Vec<CanonExpr>,
    },
    Prod {
        num: Vec<CanonExpr>,
        den: Vec<CanonExpr>,
    },
}

impl CanonExpr {
    fn from_expr(expr: &Expr) -> Self {
        match expr {
            Expr::Num(n) => CanonExpr::Num(*n),
            Expr::Binary {
                op: Op::Add | Op::Sub,
                ..
            } => {
                let (mut pos, mut neg) = (Vec::new(), Vec::new());
                collect_additive(expr, true, &mut pos, &mut neg);
                pos.sort();
                neg.sort();
                CanonExpr::Sum { pos, neg }
            }
            Expr::Binary {
                op: Op::Mul | Op::Div,
                ..
            } => {
                let (mut num, mut den) = (Vec::new(), Vec::new());
                collect_multiplicative(expr, true, &mut num, &mut den);
                num.sort();
                den.sort();
                CanonExpr::Prod { num, den }
            }
        }
    }
}

fn collect_additive(
    expr: &Expr,
    positive: bool,
    pos: &mut Vec<CanonExpr>,
    neg: &mut Vec<CanonExpr>,
) {
    match expr {
        Expr::Binary {
            op: Op::Add,
            left,
            right,
        } => {
            collect_additive(left, positive, pos, neg);
            collect_additive(right, positive, pos, neg);
        }
        Expr::Binary {
            op: Op::Sub,
            left,
            right,
        } => {
            collect_additive(left, positive, pos, neg);
            collect_additive(right, !positive, pos, neg);
        }
        other => {
            let target = if positive { pos } else { neg };
            target.push(CanonExpr::from_expr(other));
        }
    }
}

fn collect_multiplicative(
    expr: &Expr,
    in_numerator: bool,
    num: &mut Vec<CanonExpr>,
    den: &mut Vec<CanonExpr>,
) {
    match expr {
        Expr::Binary {
            op: Op::Mul,
            left,
            right,
        } => {
            collect_multiplicative(left, in_numerator, num, den);
            collect_multiplicative(right, in_numerator, num, den);
        }
        Expr::Binary {
            op: Op::Div,
            left,
            right,
        } => {
            collect_multiplicative(left, in_numerator, num, den);
            collect_multiplicative(right, !in_numerator, num, den);
        }
        other => {
            let target = if in_numerator { num } else { den };
            target.push(CanonExpr::from_expr(other));
        }
    }
}

/// Parses and evaluates an RPN token sequence under Countdown rules.
pub fn eval_rpn(tokens: &[Token]) -> Option<i64> {
    Expr::from_rpn(tokens)?.eval()
}

/// Formats an RPN token sequence as a minimal-parentheses infix string.
pub fn format_infix(tokens: &[Token]) -> Option<String> {
    Some(Expr::from_rpn(tokens)?.format_infix())
}

/// Removes algebraically equivalent solutions (by [`CanonExpr`]) and returns
/// `(infix, tokens)` pairs sorted by token count, then lexicographically by infix string.
pub fn deduplicate_solutions(solutions: Vec<Vec<Token>>) -> Vec<(String, Vec<Token>)> {
    let mut unique: HashMap<CanonExpr, (String, Vec<Token>)> = HashMap::new();

    for tokens in solutions {
        let Some(expr) = Expr::from_rpn(&tokens) else {
            continue;
        };
        let key = CanonExpr::from_expr(&expr);
        let infix = expr.format_infix();

        match unique.entry(key) {
            Entry::Occupied(mut entry) => {
                let existing = entry.get();
                if (infix.len(), &infix) < (existing.0.len(), &existing.0) {
                    entry.insert((infix, tokens));
                }
            }
            Entry::Vacant(entry) => {
                entry.insert((infix, tokens));
            }
        }
    }

    let mut result: Vec<(String, Vec<Token>)> = unique.into_values().collect();
    result.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then_with(|| a.0.cmp(&b.0)));
    result
}

/// Verifies that `tokens` is valid RPN, uses only a subset of `available` numbers
/// (respecting multiplicities), and evaluates to `target`.
pub fn verify_solution(tokens: &[Token], available: &[i64], target: i64) -> Result<(), String> {
    check_number_usage(tokens, available)?;
    let value = eval_rpn(tokens).ok_or_else(|| "invalid RPN expression".to_string())?;
    if value != target {
        return Err(format!(
            "expression evaluates to {value}, expected {target}"
        ));
    }
    Ok(())
}

fn check_number_usage(tokens: &[Token], available: &[i64]) -> Result<(), String> {
    let mut remaining: HashMap<i64, usize> = HashMap::new();
    for &n in available {
        *remaining.entry(n).or_default() += 1;
    }

    for &tok in tokens {
        if let Token::Num(n) = tok {
            let count = remaining.get_mut(&n).filter(|c| **c > 0);
            match count {
                Some(c) => *c -= 1,
                None => return Err(format!("number {n} is not available in starting numbers")),
            }
        }
    }
    Ok(())
}
