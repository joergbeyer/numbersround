//! Meet-in-the-middle target probing and RPN expression reconstruction for [`DpTable`].

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use super::{DpTable, MaskValues, canonical_splits};
use crate::{Op, Token};

impl DpTable {
    /// Searches levels in increasing cardinality order, returning a solution using
    /// the fewest possible input numbers.
    pub(super) fn find_shortest(&mut self, target: u32) -> Option<Vec<Token>> {
        let n = self.sorted.len();
        let max_k = self.max_stored_level();

        for k in 2..=max_k {
            if let Some(sol) = self.search_level_one(k, target) {
                return Some(sol);
            }
            self.build_level(k);
        }

        if n >= 3
            && let Some(sol) = self.search_level_one(n - 1, target)
        {
            return Some(sol);
        }

        if let Some(sol) = self.reconstruct_one(self.full_mask(), target) {
            return Some(sol);
        }

        (n >= 3)
            .then(|| self.search_full_with_single_split(target))
            .flatten()
    }

    fn search_level_one(&self, k: usize, target: u32) -> Option<Vec<Token>> {
        self.by_level[k]
            .par_iter()
            .find_map_any(|&mask| self.reconstruct_one(mask, target))
    }

    /// Checks `(1, n - 1)` splits of the full mask without materializing level `n - 1`.
    fn search_full_with_single_split(&self, target: u32) -> Option<Vec<Token>> {
        let n = self.sorted.len();
        let full = self.full_mask();

        self.by_level[n - 1].par_iter().find_map_any(|&mask| {
            let x = self.sorted[(full ^ mask).trailing_zeros() as usize];
            for &(w, op, w_is_left) in needed_partner_values(x, target).as_slice() {
                if let Some(sub) = self.reconstruct_one(mask, w) {
                    return Some(combine_with_single(sub, x, op, w_is_left));
                }
            }
            None
        })
    }

    fn reconstruct_one(&self, mask: usize, val: u32) -> Option<Vec<Token>> {
        if mask.count_ones() == 1 {
            let num = self.sorted[mask.trailing_zeros() as usize];
            return (num == val).then(|| vec![Token::Num(num as i64)]);
        }

        for (ca, cb) in canonical_splits(mask, &self.canon) {
            let (Some(mva), Some(mvb)) = (&self.dp[ca], &self.dp[cb]) else {
                continue;
            };
            let (sm, smv, lm, lmv) = order_by_size(ca, mva, cb, mvb);

            for &vs in smv.as_slice() {
                for &(vl, op, vl_is_left) in needed_partner_values(vs, val).as_slice() {
                    if !lmv.contains(vl) {
                        continue;
                    }
                    let (ml, vl_side, mr, vr_side) = if vl_is_left {
                        (lm, vl, sm, vs)
                    } else {
                        (sm, vs, lm, vl)
                    };
                    let mut left = self.reconstruct_one(ml, vl_side)?;
                    let right = self.reconstruct_one(mr, vr_side)?;
                    left.extend_from_slice(&right);
                    left.push(Token::Operator(op));
                    return Some(left);
                }
            }
        }
        None
    }

    /// Reconstructs all valid RPN expressions reaching `target` across all subset sizes.
    pub(super) fn find_all(&mut self, target: u32) -> Vec<Vec<Token>> {
        let n = self.sorted.len();
        let max_k = self.max_stored_level();

        for k in 2..=max_k {
            self.build_level(k);
        }

        let mut rec = Reconstructor::new(self);
        let mut results = Vec::new();

        for k in 1..=max_k {
            for &mask in &self.by_level[k] {
                if self.dp[mask].as_ref().unwrap().contains(target) {
                    results.extend(rec.all_for(mask, target));
                }
            }
        }

        if n >= 3 {
            for &mask in &self.by_level[n - 1] {
                results.extend(rec.all_for(mask, target));
            }
        }

        if n >= 2 {
            results.extend(rec.all_for(self.full_mask(), target));
        }

        if n >= 3 {
            let full = self.full_mask();
            for &mask in &self.by_level[n - 1] {
                let x = self.sorted[(full ^ mask).trailing_zeros() as usize];
                for &(w, op, w_is_left) in needed_partner_values(x, target).as_slice() {
                    for sub in rec.all_for(mask, w) {
                        results.push(combine_with_single(sub, x, op, w_is_left));
                    }
                }
            }
        }

        results
    }
}

struct Reconstructor<'a> {
    table: &'a DpTable,
    memo: FxHashMap<(usize, u32), Vec<Vec<Token>>>,
}

impl<'a> Reconstructor<'a> {
    fn new(table: &'a DpTable) -> Self {
        Self {
            table,
            memo: FxHashMap::default(),
        }
    }

    fn all_for(&mut self, mask: usize, val: u32) -> Vec<Vec<Token>> {
        if let Some(cached) = self.memo.get(&(mask, val)) {
            return cached.clone();
        }

        let results = if mask.count_ones() == 1 {
            let num = self.table.sorted[mask.trailing_zeros() as usize];
            if num == val {
                vec![vec![Token::Num(num as i64)]]
            } else {
                Vec::new()
            }
        } else {
            self.expand_splits(mask, val)
        };

        self.memo.insert((mask, val), results.clone());
        results
    }

    fn expand_splits(&mut self, mask: usize, val: u32) -> Vec<Vec<Token>> {
        let mut out = Vec::new();
        for (ca, cb) in canonical_splits(mask, &self.table.canon) {
            let (Some(mva), Some(mvb)) = (&self.table.dp[ca], &self.table.dp[cb]) else {
                continue;
            };
            let (sm, smv, lm, lmv) = order_by_size(ca, mva, cb, mvb);
            let pairs = collect_matching_pairs(smv, lmv, val);

            for (vs, vl, op, vl_is_left) in pairs {
                let (ml, vl_side, mr, vr_side) = if vl_is_left {
                    (lm, vl, sm, vs)
                } else {
                    (sm, vs, lm, vl)
                };
                let lefts = self.all_for(ml, vl_side);
                let rights = self.all_for(mr, vr_side);
                for l in &lefts {
                    for r in &rights {
                        let mut expr = Vec::with_capacity(l.len() + r.len() + 1);
                        expr.extend_from_slice(l);
                        expr.extend_from_slice(r);
                        expr.push(Token::Operator(op));
                        out.push(expr);
                    }
                }
            }
        }
        out
    }
}

/// Stack-allocated buffer for the at most 6 candidate partner entries produced by
/// `needed_partner_values`, avoiding heap allocations in the reconstruction hot loop.
struct PartnerBuf {
    items: [(u32, Op, bool); 6],
    len: usize,
}

impl PartnerBuf {
    #[inline]
    fn new() -> Self {
        Self {
            items: [(0, Op::Add, false); 6],
            len: 0,
        }
    }

    #[inline]
    fn push(&mut self, item: (u32, Op, bool)) {
        self.items[self.len] = item;
        self.len += 1;
    }

    #[inline]
    fn as_slice(&self) -> &[(u32, Op, bool)] {
        &self.items[..self.len]
    }
}

fn order_by_size<'a>(
    ca: usize,
    mva: &'a MaskValues,
    cb: usize,
    mvb: &'a MaskValues,
) -> (usize, &'a MaskValues, usize, &'a MaskValues) {
    if mva.len() <= mvb.len() {
        (ca, mva, cb, mvb)
    } else {
        (cb, mvb, ca, mva)
    }
}

fn collect_matching_pairs(
    smv: &MaskValues,
    lmv: &MaskValues,
    target: u32,
) -> Vec<(u32, u32, Op, bool)> {
    let mut pairs = Vec::new();
    for &vs in smv.as_slice() {
        for &(vl, op, vl_is_left) in needed_partner_values(vs, target).as_slice() {
            if lmv.contains(vl) {
                pairs.push((vs, vl, op, vl_is_left));
            }
        }
    }
    pairs
}

fn combine_with_single(mut sub: Vec<Token>, x: u32, op: Op, sub_is_left: bool) -> Vec<Token> {
    let x_tok = Token::Num(x as i64);
    if sub_is_left {
        sub.push(x_tok);
        sub.push(Token::Operator(op));
        sub
    } else {
        let mut expr = Vec::with_capacity(sub.len() + 2);
        expr.push(x_tok);
        expr.extend_from_slice(&sub);
        expr.push(Token::Operator(op));
        expr
    }
}

/// Returns candidate `(partner_value, op, partner_is_left)` triples such that
/// combining `partner_value` and `vs` via `op` yields `target`.
fn needed_partner_values(vs: u32, target: u32) -> PartnerBuf {
    let mut out = PartnerBuf::new();
    if target > vs {
        out.push((target - vs, Op::Add, false));
    }
    if let Some(vl) = target.checked_add(vs) {
        out.push((vl, Op::Sub, true));
    }
    if vs > target {
        out.push((vs - target, Op::Sub, false));
    }
    if vs > 1 && target.is_multiple_of(vs) {
        let vl = target / vs;
        if vl > 1 {
            out.push((vl, Op::Mul, false));
        }
    }
    if vs > 1
        && let Some(vl) = target.checked_mul(vs)
    {
        out.push((vl, Op::Div, true));
    }
    if target > 0 && vs.is_multiple_of(target) {
        let vl = vs / target;
        if vl > 1 {
            out.push((vl, Op::Div, false));
        }
    }
    out
}
