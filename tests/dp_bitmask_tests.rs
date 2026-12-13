use std::collections::HashSet;

use numbersround::solver::dp::{build_canon_table, canonical_splits};

/// Extracts the sorted multiset of values selected by `mask` from `sorted`.
fn mask_values(sorted: &[u32], mask: usize) -> Vec<u32> {
    (0..sorted.len())
        .filter(|&i| (mask & (1 << i)) != 0)
        .map(|i| sorted[i])
        .collect()
}

#[test]
fn canon_table_is_identity_for_distinct_numbers() {
    let sorted = [1, 2, 5, 10];
    let canon = build_canon_table(&sorted);

    assert_eq!(canon.len(), 1 << sorted.len());
    for (mask, &c) in canon.iter().enumerate() {
        assert_eq!(c, mask);
    }
}

#[test]
fn canon_table_collapses_all_identical_numbers_by_popcount() {
    let sorted = [7, 7, 7, 7];
    let canon = build_canon_table(&sorted);

    for (mask, &c) in canon.iter().enumerate() {
        let k = mask.count_ones();
        assert_eq!(c, (1usize << k) - 1);
    }
}

#[test]
fn canon_table_preserves_invariants_with_mixed_duplicates() {
    let sorted = [2, 2, 5, 5, 5];
    let canon = build_canon_table(&sorted);
    let total = 1usize << sorted.len();

    for m in 0..total {
        let c = canon[m];
        // Idempotent: canonicalizing twice changes nothing.
        assert_eq!(canon[c], c);
        // Preserves subset cardinality.
        assert_eq!(c.count_ones(), m.count_ones());
        // Selects the exact same multiset of input values.
        assert_eq!(mask_values(&sorted, c), mask_values(&sorted, m));
    }

    // Two masks share a canonical representative iff they select the same multiset.
    for m1 in 0..total {
        for m2 in 0..total {
            let same_multiset = mask_values(&sorted, m1) == mask_values(&sorted, m2);
            assert_eq!(canon[m1] == canon[m2], same_multiset);
        }
    }
}

#[test]
fn canonical_splits_for_distinct_elements_has_exact_bipartition_count() {
    let sorted = [1, 2, 3, 4];
    let canon = build_canon_table(&sorted);
    let full = (1usize << sorted.len()) - 1;

    let splits = canonical_splits(full, &canon);
    // Unordered non-empty bipartitions of 4 distinct elements: (2^4 - 2) / 2 = 7.
    assert_eq!(splits.len(), 7);
    for &(ca, cb) in &splits {
        assert!(ca > 0 && cb > 0 && ca <= cb);
        assert_eq!(ca.count_ones() + cb.count_ones(), 4);
    }
}

#[test]
fn canonical_splits_deduplicates_duplicate_inputs() {
    let sorted = [2, 2, 5, 5];
    let canon = build_canon_table(&sorted);
    let full = 0b1111;

    let splits = canonical_splits(full, &canon);
    // Distinct unordered bipartitions of {2, 2, 5, 5}:
    // {2}|{2,5,5}, {5}|{2,2,5}, {2,2}|{5,5}, {2,5}|{2,5} -> 4 instead of 7.
    assert_eq!(splits.len(), 4);

    let multisets: HashSet<(Vec<u32>, Vec<u32>)> = splits
        .iter()
        .map(|&(ca, cb)| {
            let mut a = mask_values(&sorted, ca);
            let mut b = mask_values(&sorted, cb);
            if (a.len(), &a) > (b.len(), &b) {
                std::mem::swap(&mut a, &mut b);
            }
            (a, b)
        })
        .collect();

    let expected: HashSet<(Vec<u32>, Vec<u32>)> = [
        (vec![2], vec![2, 5, 5]),
        (vec![5], vec![2, 2, 5]),
        (vec![2, 2], vec![5, 5]),
        (vec![2, 5], vec![2, 5]),
    ]
    .into_iter()
    .collect();

    assert_eq!(multisets, expected);
}

#[test]
fn canonical_splits_covers_every_submask_without_duplicates() {
    let sorted = [1, 2, 2, 5, 5];
    let canon = build_canon_table(&sorted);
    let total = 1usize << sorted.len();

    for mask in 1..total {
        if canon[mask] != mask || mask.count_ones() < 2 {
            continue;
        }
        let splits = canonical_splits(mask, &canon);
        let split_set: HashSet<(usize, usize)> = splits.iter().copied().collect();
        // No duplicate pairs in output.
        assert_eq!(splits.len(), split_set.len());

        // Every non-empty proper submask split must appear in canonical form.
        let mut sub = (mask - 1) & mask;
        while sub > 0 {
            let other = mask ^ sub;
            let (ca, cb) = (canon[sub], canon[other]);
            let pair = if ca <= cb { (ca, cb) } else { (cb, ca) };
            assert!(split_set.contains(&pair));
            sub = (sub - 1) & mask;
        }
    }
}
