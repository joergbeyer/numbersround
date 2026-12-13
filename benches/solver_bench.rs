use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use numbersround::{
    RpnNaiveSolver, RpnParSolver, RpnPrunedSolver, Solver, SubsetDpSolver, deduplicate_solutions,
};

struct BenchCase {
    name: &'static str,
    numbers: &'static [i64],
    target: i64,
    include_naive: bool,
}

const CASES: &[BenchCase] = &[
    BenchCase {
        name: "solvable_5",
        numbers: &[25, 75, 1, 10, 8],
        target: 697,
        include_naive: true,
    },
    BenchCase {
        name: "unsolvable_5",
        numbers: &[25, 50, 1, 2, 7],
        target: 947,
        include_naive: true,
    },
    BenchCase {
        name: "solvable_6_unique",
        numbers: &[25, 75, 3, 6, 8, 9],
        target: 817,
        include_naive: true,
    },
    BenchCase {
        name: "unsolvable_6_unique",
        numbers: &[25, 50, 1, 2, 7, 8],
        target: 947,
        include_naive: false,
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

fn bench_solve_one(c: &mut Criterion) {
    let mut group = c.benchmark_group("solve_one");

    for case in CASES {
        for solver in all_solvers() {
            if !case.include_naive && solver.name() == "rpn-naive" {
                continue;
            }
            let id = BenchmarkId::new(solver.name(), case.name);
            group.bench_with_input(id, case, |b, case| {
                b.iter(|| solver.solve_one(black_box(case.numbers), black_box(case.target)));
            });
        }
    }

    group.finish();
}

fn bench_solve_all(c: &mut Criterion) {
    let mut group = c.benchmark_group("solve_all");
    let numbers = &[25, 75, 3, 6, 8, 9];
    let target = 817;

    for solver in all_solvers()
        .into_iter()
        .filter(|s| s.name() != "rpn-naive")
    {
        group.bench_function(solver.name(), |b| {
            b.iter(|| solver.solve_all(black_box(numbers), black_box(target)));
        });
    }

    group.finish();
}

fn bench_deduplicate(c: &mut Criterion) {
    let raw = RpnPrunedSolver.solve_all(&[25, 75, 3, 6, 8, 9], 817);
    assert!(!raw.is_empty());

    c.bench_function("deduplicate_solutions/solvable_6_unique", |b| {
        b.iter_batched(
            || raw.clone(),
            |solutions| black_box(deduplicate_solutions(solutions)),
            BatchSize::SmallInput,
        );
    });
}

criterion_group!(benches, bench_solve_one, bench_solve_all, bench_deduplicate);
criterion_main!(benches);
