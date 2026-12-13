use numbersround::{
    Expr, Op, Token, canonical_key, deduplicate_solutions, format_infix, verify_solution,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn num(n: i64) -> Token {
        Token::Num(n)
    }
    fn op(o: Op) -> Token {
        Token::Operator(o)
    }

    #[test]
    fn op_apply_enforces_countdown_rules() {
        assert_eq!(Op::Add.apply(3, 4), Some(7));
        assert_eq!(Op::Add.apply(i64::MAX, 1), None);

        assert_eq!(Op::Sub.apply(5, 3), Some(2));
        assert_eq!(Op::Sub.apply(5, 5), None);
        assert_eq!(Op::Sub.apply(3, 5), None);

        assert_eq!(Op::Mul.apply(6, 7), Some(42));
        assert_eq!(Op::Mul.apply(i64::MAX, 2), None);

        assert_eq!(Op::Div.apply(12, 4), Some(3));
        assert_eq!(Op::Div.apply(12, 5), None);
        assert_eq!(Op::Div.apply(12, 0), None);
    }

    #[test]
    fn from_rpn_rejects_malformed_sequences() {
        assert!(Expr::from_rpn(&[]).is_none());
        assert!(Expr::from_rpn(&[num(1), num(2)]).is_none());
        assert!(Expr::from_rpn(&[num(1), op(Op::Add)]).is_none());
        assert!(Expr::from_rpn(&[op(Op::Mul)]).is_none());
    }

    #[test]
    fn format_infix_uses_minimal_parentheses() {
        // (2 + 3) * 4
        let t = [num(2), num(3), op(Op::Add), num(4), op(Op::Mul)];
        assert_eq!(format_infix(&t).as_deref(), Some("(2 + 3) * 4"));

        // 10 - (5 - 2) vs. 10 - 5 - 2
        let right_sub = [num(10), num(5), num(2), op(Op::Sub), op(Op::Sub)];
        assert_eq!(format_infix(&right_sub).as_deref(), Some("10 - (5 - 2)"));

        let left_sub = [num(10), num(5), op(Op::Sub), num(2), op(Op::Sub)];
        assert_eq!(format_infix(&left_sub).as_deref(), Some("10 - 5 - 2"));

        // 24 / (6 / 2) vs. 24 / 6 / 2
        let right_div = [num(24), num(6), num(2), op(Op::Div), op(Op::Div)];
        assert_eq!(format_infix(&right_div).as_deref(), Some("24 / (6 / 2)"));

        let left_div = [num(24), num(6), op(Op::Div), num(2), op(Op::Div)];
        assert_eq!(format_infix(&left_div).as_deref(), Some("24 / 6 / 2"));
    }

    #[test]
    fn verify_solution_checks_multiset_and_target() {
        let valid = [num(25), num(4), op(Op::Mul)];
        assert!(verify_solution(&valid, &[25, 4, 1], 100).is_ok());
        assert!(verify_solution(&valid, &[25, 4, 1], 99).is_err());

        // Uses 5 twice although only one 5 is available.
        let reused = [num(5), num(5), op(Op::Add)];
        assert!(verify_solution(&reused, &[5, 2], 10).is_err());
        assert!(verify_solution(&reused, &[5, 5], 10).is_ok());
    }

    #[test]
    fn canonical_key_flattens_additive_chains() {
        // 10 - (5 - 2) == (10 + 2) - 5
        let a = [num(10), num(5), num(2), op(Op::Sub), op(Op::Sub)];
        let b = [num(10), num(2), op(Op::Add), num(5), op(Op::Sub)];
        assert_eq!(canonical_key(&a), canonical_key(&b));
    }

    #[test]
    fn canonical_key_flattens_multiplicative_chains() {
        // 12 / (6 / 2) == (12 * 2) / 6
        let a = [num(12), num(6), num(2), op(Op::Div), op(Op::Div)];
        let b = [num(12), num(2), op(Op::Mul), num(6), op(Op::Div)];
        assert_eq!(canonical_key(&a), canonical_key(&b));
    }

    #[test]
    fn deduplicate_prefers_shorter_infix_and_fewer_tokens() {
        let with_parens = vec![num(10), num(5), num(2), op(Op::Sub), op(Op::Sub)]; // "10 - (5 - 2)"
        let without_parens = vec![num(10), num(2), op(Op::Add), num(5), op(Op::Sub)]; // "10 + 2 - 5"
        let shorter_expr = vec![num(7)];

        let deduped = deduplicate_solutions(vec![with_parens, without_parens, shorter_expr]);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].0, "7");
        assert_eq!(deduped[1].0, "10 + 2 - 5");
    }

    #[test]
    fn deduplicate_solutions_skips_invalid_rpn() {
        let valid = vec![Token::Num(3), Token::Num(4), Token::Operator(Op::Add)];
        let inputs = vec![
            vec![],                             // empty
            vec![Token::Operator(Op::Add)],     // stack underflow
            vec![Token::Num(3), Token::Num(4)], // leftover values on stack
            valid.clone(),
        ];

        let unique = deduplicate_solutions(inputs);
        assert_eq!(unique.len(), 1);
        assert_eq!(unique[0].1, valid);
    }
}
