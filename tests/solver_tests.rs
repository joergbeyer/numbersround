use std::collections::BTreeSet;
use std::time::Instant;

use numbersround::{
    CanonExpr, RpnNaiveSolver, RpnParSolver, RpnPrunedSolver, Solver, SubsetDpSolver, Token,
    canonical_key, deduplicate_solutions, verify_solution,
};

struct TestCase {
    name: &'static str,
    numbers: &'static [i64],
    target: i64,
    solvable: bool,
}

const CASES: &[TestCase] = &[
    TestCase {
        name: "solvable_6_unique",
        numbers: &[25, 75, 3, 6, 8, 9],
        target: 817,
        solvable: true,
    },
    TestCase {
        name: "solvable_6_duplicates",
        numbers: &[25, 50, 3, 3, 7, 7],
        target: 821,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_6_unique",
        numbers: &[25, 50, 1, 2, 7, 8],
        target: 947,
        solvable: false,
    },
    TestCase {
        name: "unsolvable_6_duplicates",
        numbers: &[25, 50, 6, 6, 7, 8],
        target: 727,
        solvable: false,
    },
];

const SCALING_CASES: &[TestCase] = &[
    TestCase {
        name: "unsolvable_6",
        numbers: &[25, 50, 1, 2, 7, 8],
        target: 947,
        solvable: false,
    },
    TestCase {
        name: "solvable_7",
        numbers: &[25, 50, 1, 2, 3, 7, 8],
        target: 20_003,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_7",
        numbers: &[25, 50, 1, 2, 3, 7, 8],
        target: 20_091,
        solvable: false,
    },
    TestCase {
        name: "solvable_8",
        numbers: &[25, 50, 75, 1, 2, 3, 7, 8],
        target: 500_003,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_8",
        numbers: &[25, 50, 75, 1, 2, 3, 7, 8],
        target: 500_011,
        solvable: false,
    },
    TestCase {
        name: "solvable_9",
        numbers: &[25, 1, 2, 3, 4, 5, 6, 7, 8],
        target: 1_000_000,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_9",
        numbers: &[25, 1, 2, 3, 4, 5, 6, 7, 8],
        target: 1_000_001,
        solvable: false,
    },
    TestCase {
        name: "solvable_10_k10",
        numbers: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
        target: 1_000_008,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_10",
        numbers: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
        target: 1_000_001,
        solvable: false,
    },
    TestCase {
        name: "solvable_11_k11",
        numbers: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10],
        target: 5_000_001,
        solvable: true,
    },
    TestCase {
        name: "unsolvable_11",
        numbers: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10],
        target: 5_000_002,
        solvable: false,
    },
    TestCase {
        name: "unsolvable_12",
        numbers: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 9, 10, 10],
        target: 50_000_001,
        solvable: false,
    },
    TestCase {
        name: "solvable_12",
        numbers: &[100, 75, 75, 50, 25, 1, 2, 3, 4, 5, 6, 7],
        target: 100_000,
        solvable: true,
    },
];

fn all_solvers() -> Vec<Box<dyn Solver>> {
    vec![
        Box::new(RpnNaiveSolver),
        Box::new(RpnPrunedSolver),
        Box::new(RpnParSolver),
        Box::new(SubsetDpSolver),
    ]
}

fn find_scaling_case(name: &str) -> &'static TestCase {
    SCALING_CASES
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("unknown scaling case: {name}"))
}

fn canonical_set(solver: &dyn Solver, case: &TestCase) -> BTreeSet<CanonExpr> {
    let raw = solver.solve_all(case.numbers, case.target);
    let unique = deduplicate_solutions(raw);
    for (_, tokens) in &unique {
        verify_solution(tokens, case.numbers, case.target)
            .unwrap_or_else(|e| panic!("{} / {}: {e}", solver.name(), case.name));
    }
    unique
        .into_iter()
        .map(|(_, tokens)| canonical_key(&tokens).expect("valid RPN"))
        .collect()
}

#[test]
fn all_solvers_pass_solve_one() {
    for solver in all_solvers() {
        for case in CASES {
            let result = solver.solve_one(case.numbers, case.target);
            match (case.solvable, result) {
                (true, Some(tokens)) => {
                    verify_solution(&tokens, case.numbers, case.target)
                        .unwrap_or_else(|e| panic!("{} / {}: {e}", solver.name(), case.name));
                }
                (true, None) => {
                    panic!("{} found no solution for {}", solver.name(), case.name)
                }
                (false, Some(tokens)) => {
                    panic!(
                        "{} found unexpected solution for {}: {tokens:?}",
                        solver.name(),
                        case.name
                    )
                }
                (false, None) => {}
            }
        }
    }
}

#[test]
fn all_solvers_handle_trivial_edge_cases() {
    for solver in all_solvers() {
        let name = solver.name();

        // Empty input and non-positive target.
        assert!(
            solver.solve_one(&[], 10).is_none(),
            "{name}: empty solve_one"
        );
        assert!(
            solver.solve_all(&[], 10).is_empty(),
            "{name}: empty solve_all"
        );
        assert!(
            solver.solve_one(&[25, 4], 0).is_none(),
            "{name}: zero target solve_one"
        );
        assert!(
            solver.solve_all(&[25, 4], 0).is_empty(),
            "{name}: zero target solve_all"
        );

        // Single-element hit and miss.
        let hit = solver
            .solve_one(&[42], 42)
            .unwrap_or_else(|| panic!("{name} missed single-number hit"));
        verify_solution(&hit, &[42], 42).unwrap();
        assert_eq!(
            solver.solve_all(&[42], 42).len(),
            1,
            "{name}: single solve_all"
        );
        assert!(
            solver.solve_one(&[42], 43).is_none(),
            "{name}: single miss solve_one"
        );
        assert!(
            solver.solve_all(&[42], 43).is_empty(),
            "{name}: single miss solve_all"
        );

        // Two-element boundary (exercises n == 2 paths without n >= 3 branches in DP).
        let pair = solver
            .solve_one(&[3, 7], 21)
            .unwrap_or_else(|| panic!("{name} missed 2-number hit"));
        verify_solution(&pair, &[3, 7], 21).unwrap();
        let all_pair = solver.solve_all(&[3, 7], 21);
        assert!(!all_pair.is_empty(), "{name}: 2-number solve_all");
        for tokens in &all_pair {
            verify_solution(tokens, &[3, 7], 21).unwrap();
        }

        // Target already present among multiple starting numbers.
        let direct = solver
            .solve_one(&[25, 4, 7], 25)
            .unwrap_or_else(|| panic!("{name} missed direct hit"));
        verify_solution(&direct, &[25, 4, 7], 25).unwrap();
        let all_direct = solver.solve_all(&[25, 4, 7], 25);
        assert!(!all_direct.is_empty(), "{name}: direct solve_all");
        for tokens in &all_direct {
            verify_solution(tokens, &[25, 4, 7], 25).unwrap();
        }
    }
}

#[test]
fn all_solvers_agree_on_solve_all() {
    let solvers = all_solvers();
    let reference = &solvers[0];

    for case in CASES {
        let expected = canonical_set(reference.as_ref(), case);
        assert_eq!(
            !expected.is_empty(),
            case.solvable,
            "reference contradicts case.solvable for {}",
            case.name
        );

        for solver in &solvers[1..] {
            let actual = canonical_set(solver.as_ref(), case);
            assert_eq!(
                actual,
                expected,
                "mismatch between {} and {} on {}",
                reference.name(),
                solver.name(),
                case.name
            );
        }
    }
}

#[test]
#[ignore]
fn benchmark_scaling_cases() {
    let full = std::env::var("BENCH_FULL").as_deref() == Ok("1");

    println!("| Case | n | Target | `rpn-naive` | `rpn-pruned` | `rpn-par` | `subset-dp` |");
    println!("|---|---:|---:|---:|---:|---:|---:|");

    for case in SCALING_CASES {
        let n = case.numbers.len();
        let mut cols = Vec::with_capacity(4);

        for solver in all_solvers() {
            let skip = match solver.name() {
                "rpn-naive" => n >= 8 && !(full && n == 8 && !case.solvable),
                "rpn-pruned" => n >= 9,
                "rpn-par" => n >= 10,
                _ => false,
            };
            if skip {
                cols.push("–".to_string());
                continue;
            }

            let start = Instant::now();
            let res = solver.solve_one(case.numbers, case.target);
            let elapsed = start.elapsed();

            assert_eq!(
                res.is_some(),
                case.solvable,
                "{} / {}",
                solver.name(),
                case.name
            );
            if let Some(tokens) = &res {
                verify_solution(tokens, case.numbers, case.target).unwrap();
            }
            cols.push(format!("{elapsed:.2?}"));
        }

        println!(
            "| {} | {} | {} | {} |",
            case.name,
            n,
            case.target,
            cols.join(" | ")
        );
    }
}

#[test]
fn solvers_report_expected_unique_names() {
    let names: Vec<&str> = all_solvers().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["rpn-naive", "rpn-pruned", "rpn-par", "subset-dp"]);
}

/// Short PGO training workload (excludes n=12 to keep instrumented runtime reasonable).
#[test]
#[ignore]
fn pgo_training_workload() {
    let c10 = find_scaling_case("unsolvable_10");
    assert!(SubsetDpSolver.solve_one(c10.numbers, c10.target).is_none());

    let c8 = find_scaling_case("unsolvable_8");
    assert!(RpnParSolver.solve_one(c8.numbers, c8.target).is_none());
}

/// Compact A/B comparison across compiler build profiles (default vs. LTO+native vs. PGO).
#[test]
#[ignore]
fn benchmark_compiler_cases() {
    let label = std::env::var("BENCH_LABEL").unwrap_or_else(|_| "unknown".into());
    for name in ["unsolvable_11", "unsolvable_12"] {
        let case = find_scaling_case(name);
        let start = Instant::now();
        let res = SubsetDpSolver.solve_one(case.numbers, case.target);
        let elapsed = start.elapsed();
        assert_eq!(res.is_some(), case.solvable);
        println!("| {label} | {name} | {elapsed:.2?} |");
    }
}

#[test]
#[ignore]
fn find_unsolvable_targets() {
    let numbers = [25, 75, 3, 6, 8, 9];
    let solver = SubsetDpSolver;
    let missing: Vec<i64> = (100..=999)
        .filter(|&t| solver.solve_one(&numbers, t).is_none())
        .collect();
    println!("Unreachable ({}): {:?}", missing.len(), missing);
}

#[test]
#[ignore]
fn throughput_curve_csv() {
    use std::time::{Duration, Instant};

    let nums = [25, 50, 75, 1, 2, 3, 7];
    let solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(RpnNaiveSolver),
        Box::new(RpnPrunedSolver),
        Box::new(RpnParSolver),
        Box::new(SubsetDpSolver),
    ];

    println!("# nums: {:?} #{}", nums, nums.len());
    println!("solver,elapsed_s,targets_checked");
    for solver in &solvers {
        let name = solver.name();
        let start = Instant::now();
        let mut target = 500;
        let mut count = 0u64;
        let mut next_mark = 1u64; // alle 1s ein Datenpunkt bis 60s

        while start.elapsed() < Duration::from_secs(60) {
            let _ = solver.solve_one(&nums, target);
            target += 1;
            count += 1;

            let secs = start.elapsed().as_secs();
            if secs >= next_mark {
                println!("{},{},{}", name, secs, count);
                next_mark = secs + 1;
            }
        }
    }
}

#[test]
#[ignore]
fn compare_naive_vs_pruned_csv() {
    use std::time::Instant;

    let nums = [25, 50, 75, 1, 2, 3, 7];
    let naive = RpnNaiveSolver;
    let pruned = RpnPrunedSolver;

    println!("target,solvable,naive_us,pruned_us,ratio_naive_to_pruned,expr_len");
    for target in 100_000..100_100 {
        let t0 = Instant::now();
        let res_naive = naive.solve_one(&nums, target);
        let naive_us = t0.elapsed().as_micros();

        let t1 = Instant::now();
        let res_pruned = pruned.solve_one(&nums, target);
        let pruned_us = t1.elapsed().as_micros().max(1);

        let solvable = res_pruned.is_some();
        let naive_len = res_naive.as_ref().map(|e| e.len()).unwrap_or(0);
        let pruned_len = res_pruned.as_ref().map(|e| e.len()).unwrap_or(0);
        let ratio = naive_us as f64 / pruned_us as f64;

        println!(
            "{},{},{},{},{:.2},{},{}",
            target, solvable, naive_us, pruned_us, ratio, naive_len, pruned_len
        );
    }
}

#[test]
#[ignore]
fn find_superlinear_case() {
    use std::time::Instant;

    let nums = [25, 50, 75, 1, 2, 3, 7, 8, 9];
    let max_num = *nums.iter().max().unwrap();

    let dp = SubsetDpSolver;
    let par = RpnParSolver;
    let pruned = RpnPrunedSolver;

    let mut checked_pruned = 0;
    for target in 2_000_000..2_005_000 {
        if dp.solve_one(&nums, target).is_none() {
            continue;
        }

        let t_par = Instant::now();
        let Some(par_sol) = par.solve_one(&nums, target) else {
            continue;
        };
        let par_ms = t_par.elapsed().as_secs_f64() * 1000.0;

        // Nur Kandidaten, bei denen rpn-par schnell war und NICHT mit der größten Zahl startet
        if par_ms > 50.0 || matches!(par_sol.first(), Some(Token::Num(v)) if *v == max_num) {
            continue;
        }

        let t_pruned = Instant::now();
        let _ = pruned.solve_one(&nums, target);
        let pruned_ms = t_pruned.elapsed().as_secs_f64() * 1000.0;
        let speedup = pruned_ms / par_ms.max(0.001);

        println!(
            "target={target} | first={:?} | pruned={pruned_ms:.1}ms | par={par_ms:.2}ms | speedup={speedup:.1}x",
            par_sol.first()
        );

        checked_pruned += 1;
        if speedup > 50.0 || checked_pruned >= 10 {
            break;
        }
    }
}
