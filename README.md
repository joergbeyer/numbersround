# numbersround

A solver for the **Countdown Numbers Round** puzzle written in Rust, exploring four algorithmic stages—from naive Reverse Polish Notation (RPN) backtracking to parallel bottom-up subset dynamic programming. See [blog.joergbeyer.com](https://blog.joergbeyer.com/posts/countdown-numbers-round-rust/) for more.

## Rules

Given a set of positive starting numbers and a target integer:

* Combine the starting numbers using `+`, `-`, `*`, and `/` to reach the target.

* Each starting number may be used at most once.

* Every intermediate result must be a strictly positive integer (no zero, negative numbers, or non-exact divisions).

## Solvers

The repository implements four solvers behind a common `Solver` trait (`solve_one` and `solve_all`):

1. **`rpn-naive`** (`RpnNaiveSolver`)

   Unpruned DFS backtracking over RPN token sequences on a stack. Simple baseline (~90 lines), fast for classic 6-number puzzles, but explodes super-exponentially on larger or unsolvable instances.

2. **`rpn-pruned`** (`RpnPrunedSolver`)

   Adds four sound algebraic symmetry-breaking rules: duplicate-input skipping, commutativity (`lhs >= rhs` for `+` and `*`), identity elimination (no `* 1` or `/ 1`), and canonical left-associative chains via `last_op` tracking. Inputs are sorted descending (`sorted_desc`).

3. **`rpn-par`** (`RpnParSolver`)

   Rayon-parallelized version of `rpn-pruned`. Partitions the search across all duplicate-free 2-number starting prefixes `(first, second)` and uses a shared `AtomicBool` for early cancellation in `solve_one`.

4. **`subset-dp`** / CLI `-s dp` (`SubsetDpSolver`)

   Parallel bottom-up subset dynamic programming:

   * **Canonical bitmasks** (`build_canon_table`) collapse duplicate starting numbers so equivalent multisets are computed once.

   * **Compact `Vec<u32>` storage** replaces `FxHashSet` after each mask is built, halving memory usage and enabling binary-search lookups *(intermediates* $> 2^{32}-1$ *are discarded; supports up to 16 starting numbers)*.

   * **Top-two-layer avoidance** (`max_stored_level = n - 2`): layers `n - 1` and `n` are never materialized in RAM and are probed on the fly via meet-in-the-middle.

   * **Parallel per level** via Rayon (`par_iter()`).

## Quick Start

```
cargo build --release
```

### Examples

```
# Find a single solution with Subset-DP
./target/release/numbersround -s dp -n 25,1,2,3,4,5,6,7,8 -t 1000000

# Quiet mode, comparing solvers on an unsolvable 8-number instance
./target/release/numbersround -q -s rpn-pruned -n 25,50,75,1,2,3,7,8 -t 500077
./target/release/numbersround -q -s rpn-par    -n 25,50,75,1,2,3,7,8 -t 500077
```

## Benchmarks

Measured on **AMD Ryzen 7 8700G (16 threads)** with `rustc 1.100.0` (default `--release` build unless noted).

### Algorithmic Scaling

| Case | n | Target | `rpn-naive` | `rpn-pruned` | `rpn-par` | `subset-dp` |
|---|---:|---:|---:|---:|---:|---:|
| `unsolvable_6` | 6 | 947 | 60.03ms | 2.94ms | 1.27ms | 144.02µs |
| `solvable_7` | 7 | 20003 | 389.58µs | 6.28ms | 468.44µs | 134.54µs |
| `unsolvable_7` | 7 | 20091 | 3.58s | 78.40ms | 10.92ms | 507.23µs |
| `solvable_8` | 8 | 500003 | – | 149.64ms | 47.23ms | 2.13ms |
| `unsolvable_8` | 8 | 500011 | – | 2.63s | 344.82ms | 1.97ms |
| `solvable_9` | 9 | 1000000 | – | – | 2.06s | 9.96ms |
| `unsolvable_9` | 9 | 1000001 | – | – | 14.11s | 7.21ms |
| `solvable_10_k10` | 10 | 1000008 | – | – | – | 74.17ms |
| `unsolvable_10` | 10 | 1000001 | – | – | – | 74.81ms |
| `solvable_11_k11` | 11 | 5000001 | – | – | – | 1.08s |
| `unsolvable_11` | 11 | 5000002 | – | – | – | 1.01s |
| `unsolvable_12` | 12 | 50000001 | – | – | – | 28.24s |
| `solvable_12` | 12 | 100000 | – | – | – | 386.76µs |

### Compiler Optimizations (`subset-dp`)

| Build | Case | Runtime | vs. `default` |
|---|---|---:|---:|
| `default` | `unsolvable_11` | 1.03s | 1.00× |
| `default` | `unsolvable_12` | 28.76s | 1.00× |
| `lto + native` | `unsolvable_11` | 868.78ms | 1.19× |
| `lto + native` | `unsolvable_12` | 24.29s | 1.18× |
| `lto + native+PGO` | `unsolvable_11` | 860.95ms | 1.20× |
| `lto + native+PGO` | `unsolvable_12` | 24.53s | 1.17× |

* **Peak RSS** (`benchmark_compiler_cases`, PGO build): `838.2 MB`

## Testing & Reproducing Benchmarks

```
# Run unit and integration tests
cargo test

# Run the full benchmark suite (requires: rustup component add llvm-tools)
./benchmark.sh

# Include rpn-naive on unsolvable_8 (~4 min) and save report to a file
./benchmark.sh --full --out BENCHMARKS.md

# Generate 60-second throughput CSV (n = 7, starting at target 500)
cargo test --release throughput_curve_csv -- --ignored --nocapture
```

## License

Licensed under the [MIT License](LICENSE).
