//! Command-line interface for the Countdown Numbers Round solver.

use std::time::Instant;

use clap::{Parser, ValueEnum};
use numbersround::puzzle::{BIG_POOL, SMALL_POOL};
use numbersround::{
    Puzzle, RpnNaiveSolver, RpnParSolver, RpnPrunedSolver, Solver, SubsetDpSolver,
    deduplicate_solutions, format_infix,
};

const DEFAULT_BIG: usize = 2;
const DEFAULT_SMALL: usize = 4;
const MAX_PRINTED_SOLUTIONS: usize = 10;

#[derive(Copy, Clone, Debug, ValueEnum)]
enum SolverKind {
    RpnNaive,
    RpnPruned,
    RpnPar,
    Dp,
}

impl SolverKind {
    fn build(self) -> Box<dyn Solver> {
        match self {
            SolverKind::RpnNaive => Box::new(RpnNaiveSolver),
            SolverKind::RpnPruned => Box::new(RpnPrunedSolver),
            SolverKind::RpnPar => Box::new(RpnParSolver),
            SolverKind::Dp => Box::new(SubsetDpSolver),
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum SolveMode {
    One,
    All,
}

#[derive(Parser, Debug)]
#[command(
    name = "numbersround",
    about = "Solver for the Countdown Numbers Round puzzle"
)]
struct Cli {
    /// Solver implementation to use
    #[arg(short, long, value_enum, default_value_t = SolverKind::Dp)]
    solver: SolverKind,

    /// Find a single solution or all algebraically distinct solutions
    #[arg(short, long, value_enum, default_value_t = SolveMode::One)]
    mode: SolveMode,

    /// Target value (required with --numbers; optional when generating, defaults to 100..=999)
    #[arg(short, long, value_parser = clap::value_parser!(i64).range(1..))]
    target: Option<i64>,

    /// Explicit starting numbers, comma-separated (e.g. --numbers 25,100,7,4,9,8)
    #[arg(
        short,
        long,
        value_delimiter = ',',
        value_parser = clap::value_parser!(i64).range(1..),
        requires = "target",
        conflicts_with_all = ["big", "small", "seed"]
    )]
    numbers: Option<Vec<i64>>,

    /// Number of large numbers when generating a puzzle (default: 2)
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=BIG_POOL.len() as i64))]
    big: Option<u8>,

    /// Number of small numbers when generating a puzzle (default: 4)
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=SMALL_POOL.len() as i64))]
    small: Option<u8>,

    /// RNG seed for reproducible puzzle generation (random if omitted)
    #[arg(long)]
    seed: Option<u64>,

    /// Suppress header lines (Solver, Numbers, Target)
    #[arg(short, long)]
    quiet: bool,
}

fn build_puzzle(cli: &Cli) -> (Puzzle, Option<u64>) {
    if let Some(nums) = &cli.numbers {
        let target = cli.target.expect("clap requires --target with --numbers");
        return (Puzzle::new(nums.clone(), target), None);
    }

    let big = cli.big.map_or(DEFAULT_BIG, usize::from);
    let small = cli.small.map_or(DEFAULT_SMALL, usize::from);
    let seed = cli.seed.unwrap_or_else(rand::random);

    let mut puzzle = Puzzle::generate(big, small, seed);
    if let Some(target) = cli.target {
        puzzle.target = target;
    }
    (puzzle, Some(seed))
}

fn run_solve_one(solver: &dyn Solver, puzzle: &Puzzle) {
    let start = Instant::now();
    match solver.solve_one(&puzzle.numbers, puzzle.target) {
        Some(tokens) => {
            let infix = format_infix(&tokens).unwrap_or_default();
            println!("1 solution found in {:?}:\n  {infix}", start.elapsed());
        }
        None => println!("No solution found in {:?}", start.elapsed()),
    }
}

fn run_solve_all(solver: &dyn Solver, puzzle: &Puzzle) {
    let start = Instant::now();
    let raw = solver.solve_all(&puzzle.numbers, puzzle.target);
    let unique = deduplicate_solutions(raw);
    println!(
        "{} distinct solutions found in {:?}",
        unique.len(),
        start.elapsed()
    );
    for (infix, _) in unique.iter().take(MAX_PRINTED_SOLUTIONS) {
        println!("  {infix}");
    }
    if unique.len() > MAX_PRINTED_SOLUTIONS {
        println!(
            "  ... ({} more omitted)",
            unique.len() - MAX_PRINTED_SOLUTIONS
        );
    }
}

fn main() {
    let cli = Cli::parse();
    let solver = cli.solver.build();
    let (puzzle, seed) = build_puzzle(&cli);

    if !cli.quiet {
        println!("Solver:  {} (mode: {:?})", solver.name(), cli.mode);
        if let Some(s) = seed {
            println!("Seed:    {s}");
        }
        println!("Numbers: {:?}", puzzle.numbers);
        println!("Target:  {}\n", puzzle.target);
    }

    match cli.mode {
        SolveMode::One => run_solve_one(solver.as_ref(), &puzzle),
        SolveMode::All => run_solve_all(solver.as_ref(), &puzzle),
    }
}
