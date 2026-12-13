//! Stage 4: parallel bottom-up subset dynamic programming solver.

mod reconstruct;

use rayon::prelude::*;
use rustc_hash::FxHashSet;

use crate::{Solver, Token};

/// Parallel bottom-up subset dynamic programming solver.
///
/// Builds the set of reachable positive integers for each canonical subset of starting
/// numbers in increasing cardinality order (`k = 1, 2, ...`):
///
/// - **Canonical duplicate masks:** identical starting numbers are collapsed via
///   [`build_canon_table`] so equivalent multisets are computed and stored once.
/// - **Compact sorted `Vec<u32>` layout:** storing sorted slices instead of hash sets
///   cuts memory usage and enables binary-search partner lookups during reconstruction.
/// - **Top-two-layer avoidance (`max_stored_level = n - 2`):** levels `n - 1` and `n`
///   are never materialized in RAM; `n - 1` splits strictly into stored levels `1..=n-2`,
///   and the full mask `n` is checked via stored `(2..=n-2, 2..=n-2)` splits plus
///   on-the-fly `(1, n - 1)` meet-in-the-middle probes (see `reconstruct`).
///
/// # Complexity & Range Caveat
///
/// - **Time:** `O(3^n)` subset bipartitions (reduced by duplicate canonicalization)
///   multiplied by the product of reachable value counts `|V(A)| * |V(B)|`.
/// - **Memory:** `O(2^n * avg(|V|))`, which becomes the dominant bottleneck beyond
///   `n = 12`.
/// - **Arithmetic range:** intermediate values are stored as `u32` to halve memory
///   footprint and cache pressure; intermediates exceeding `u32::MAX` are discarded.
///   Inputs must fit in `1..=u32::MAX` and `numbers.len() <= 16`.
pub struct SubsetDpSolver;

impl Solver for SubsetDpSolver {
    fn name(&self) -> &'static str {
        "subset-dp"
    }

    fn solve_one(&self, numbers: &[i64], target: i64) -> Option<Vec<Token>> {
        let (sorted, target_u32) = prepare_input(numbers, target)?;
        if sorted.contains(&target_u32) {
            return Some(vec![Token::Num(target)]);
        }
        if sorted.len() == 1 {
            return None;
        }

        let mut table = DpTable::new(sorted);
        table.find_shortest(target_u32)
    }

    fn solve_all(&self, numbers: &[i64], target: i64) -> Vec<Vec<Token>> {
        let Some((sorted, target_u32)) = prepare_input(numbers, target) else {
            return Vec::new();
        };

        let mut table = DpTable::new(sorted);
        table.find_all(target_u32)
    }
}

fn prepare_input(numbers: &[i64], target: i64) -> Option<(Vec<u32>, u32)> {
    assert!(
        numbers.len() <= 16,
        "SubsetDpSolver supports at most 16 starting numbers"
    );
    let target_u32 = u32::try_from(target).ok()?;
    if numbers.is_empty() || target_u32 == 0 {
        return None;
    }

    let mut sorted = Vec::with_capacity(numbers.len());
    for &n in numbers {
        assert!(n > 0, "starting numbers must be strictly positive, got {n}");
        let val = u32::try_from(n).expect("starting numbers must fit in u32");
        sorted.push(val);
    }
    sorted.sort_unstable();
    Some((sorted, target_u32))
}

struct MaskValues {
    values: Vec<u32>,
}

impl MaskValues {
    fn from_set(set: FxHashSet<u32>) -> Self {
        let mut values: Vec<u32> = set.into_iter().collect();
        values.sort_unstable();
        Self { values }
    }

    fn from_single(val: u32) -> Self {
        Self { values: vec![val] }
    }

    #[inline]
    fn contains(&self, val: u32) -> bool {
        self.values.binary_search(&val).is_ok()
    }

    #[inline]
    fn as_slice(&self) -> &[u32] {
        &self.values
    }

    #[inline]
    fn len(&self) -> usize {
        self.values.len()
    }
}

struct DpTable {
    sorted: Vec<u32>,
    canon: Vec<usize>,
    by_level: Vec<Vec<usize>>,
    dp: Vec<Option<MaskValues>>,
}

impl DpTable {
    fn new(sorted: Vec<u32>) -> Self {
        let n = sorted.len();
        let total_masks = 1usize << n;
        let canon = build_canon_table(&sorted);

        let mut by_level = vec![Vec::new(); n + 1];
        for mask in 1..total_masks {
            if canon[mask] == mask {
                by_level[mask.count_ones() as usize].push(mask);
            }
        }

        let mut dp: Vec<Option<MaskValues>> = (0..total_masks).map(|_| None).collect();
        for &mask in &by_level[1] {
            let val = sorted[mask.trailing_zeros() as usize];
            dp[mask] = Some(MaskValues::from_single(val));
        }

        Self {
            sorted,
            canon,
            by_level,
            dp,
        }
    }

    fn full_mask(&self) -> usize {
        (1usize << self.sorted.len()) - 1
    }

    /// Highest subset cardinality materialized in `self.dp`.
    ///
    /// Levels `n - 1` and `n` are probed on the fly against levels `1..=n-2`
    /// to avoid storing the two largest layers in memory.
    fn max_stored_level(&self) -> usize {
        self.sorted.len().saturating_sub(2).max(1)
    }

    fn build_level(&mut self, k: usize) {
        let computed: Vec<(usize, MaskValues)> = self.by_level[k]
            .par_iter()
            .map(|&mask| (mask, self.compute_mask(mask)))
            .collect();

        for (mask, mv) in computed {
            self.dp[mask] = Some(mv);
        }
    }

    fn compute_mask(&self, mask: usize) -> MaskValues {
        let mut set = FxHashSet::default();
        for (ca, cb) in canonical_splits(mask, &self.canon) {
            let va_list = self.dp[ca].as_ref().unwrap().as_slice();
            let vb_list = self.dp[cb].as_ref().unwrap().as_slice();

            if ca == cb {
                for (i, &va) in va_list.iter().enumerate() {
                    for &vb in &va_list[i..] {
                        combine_pair(va, vb, &mut set);
                    }
                }
            } else {
                for &va in va_list {
                    for &vb in vb_list {
                        combine_pair(va, vb, &mut set);
                    }
                }
            }
        }
        MaskValues::from_set(set)
    }
}

/// Maps every subset bitmask in `0..(1 << sorted.len())` to its canonical representative.
///
/// Expects `sorted` to be sorted in non-decreasing order. Within each run of identical
/// values, set bits are packed toward the lowest bit positions of that run, so two masks
/// share a canonical representative if and only if they select the same multiset.
pub fn build_canon_table(sorted: &[u32]) -> Vec<usize> {
    let n = sorted.len();
    let mut groups = Vec::new();
    let mut i = 0;
    while i < n {
        let start = i;
        while i < n && sorted[i] == sorted[start] {
            i += 1;
        }
        groups.push((start, i - start));
    }

    (0..(1usize << n))
        .map(|mask| {
            let mut canonical = 0usize;
            for &(start, len) in &groups {
                let group_bits = ((1usize << len) - 1) << start;
                let count = (mask & group_bits).count_ones() as usize;
                if count > 0 {
                    canonical |= ((1usize << count) - 1) << start;
                }
            }
            canonical
        })
        .collect()
}

/// Returns all unique canonical unordered bipartitions `(ca, cb)` with `ca <= cb`
/// of non-empty proper submasks of `mask`, using a table from [`build_canon_table`].
pub fn canonical_splits(mask: usize, canon: &[usize]) -> Vec<(usize, usize)> {
    if mask == 0 {
        return Vec::new();
    }

    let mut splits = Vec::new();
    let mut sub = (mask - 1) & mask;
    while sub > 0 {
        let other = mask ^ sub;
        if sub <= other {
            let (ca, cb) = (canon[sub], canon[other]);
            splits.push(if ca <= cb { (ca, cb) } else { (cb, ca) });
        }
        sub = (sub - 1) & mask;
    }
    splits.sort_unstable();
    splits.dedup();
    splits
}

#[inline]
fn combine_pair(a: u32, b: u32, out: &mut FxHashSet<u32>) {
    if let Some(v) = a.checked_add(b) {
        out.insert(v);
    }
    if a != b {
        out.insert(a.abs_diff(b));
    }
    if a > 1
        && b > 1
        && let Some(v) = a.checked_mul(b)
    {
        out.insert(v);
    }
    if b > 1 && a.is_multiple_of(b) {
        out.insert(a / b);
    }
    if a > 1 && b.is_multiple_of(a) {
        out.insert(b / a);
    }
}
