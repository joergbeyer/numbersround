use numbersround::{RpnNaiveSolver, Solver, deduplicate_solutions, verify_solution};

#[test]
fn finds_valid_solution_for_small_case() {
    let solver = RpnNaiveSolver;
    let numbers = [25, 3, 2, 1];
    let target = 77;

    let sol = solver
        .solve_one(&numbers, target)
        .expect("expected a solution");
    verify_solution(&sol, &numbers, target).unwrap();
}

#[test]
fn returns_none_when_unsolvable() {
    let solver = RpnNaiveSolver;
    let numbers = [2, 3, 5];
    let target = 99;

    assert!(solver.solve_one(&numbers, target).is_none());
    assert!(solver.solve_all(&numbers, target).is_empty());
}

#[test]
fn deduplicates_all_solutions() {
    let solver = RpnNaiveSolver;
    let numbers = [2, 3, 5];
    let target = 11;

    // 2*3 or 3*2 combined with +5 from left or right yields 4 raw RPN forms.
    let raw = solver.solve_all(&numbers, target);
    assert_eq!(raw.len(), 4);

    let unique = deduplicate_solutions(raw);
    assert_eq!(unique.len(), 1);
    for (_, tokens) in unique {
        verify_solution(&tokens, &numbers, target).unwrap();
    }
}
