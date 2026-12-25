//! The dispatcher: the comparisons that send a call to a function, and the order they run in.
//! A contract compares numbers and jumps in its functions too, so what a comparison means depends
//! on whether the dispatcher reaches it.

use super::{Ins, imm_u64, is_push, jump_destination, push_len, rejects_value};
use std::collections::BTreeSet;

/// One comparison of the selector with a constant.
pub(super) struct Comparison {
    /// The constant compared with.
    pub(super) selector: u64,
    /// The index of the JUMPI that ends the comparison.
    pub(super) jumpi: usize,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    /// Equal: jump to `body`. The next comparison follows.
    JumpsWhenEqual { body: usize },
    /// Equal: `body` follows. Otherwise jump to `next`.
    FollowsWhenEqual { body: usize, next: usize },
    /// Which half of the selectors to look in: `other`, or what follows.
    Split { other: usize },
}

/// The comparison that starts at `ins[k]`, if one does. Offsets are taken as they are written.
pub(super) fn comparison(code: &[u8], ins: &[Ins], k: usize) -> Option<Comparison> {
    let op_at = |k: usize| ins.get(k).map(|i| i.op);
    let i = ins.get(k)?;
    let width = push_len(i.op);
    if !(1..=4).contains(&width) {
        return None;
    }
    let selector = imm_u64(code, i)?;
    // PUSH dest, JUMPI at `k`: the destination.
    let jumps = |k: usize| -> Option<usize> {
        let push = ins.get(k).filter(|p| is_push(p.op) && p.imm.1 <= 3)?;
        (op_at(k + 1) == Some(0x57)).then(|| imm_u64(code, push).and_then(|d| usize::try_from(d).ok()).unwrap_or(usize::MAX))
    };
    let follows = |push: usize| -> Option<Comparison> {
        let (next, body) = (jumps(push)?, ins.get(push + 2)?.off);
        Some(Comparison { selector, jumpi: push + 1, kind: Kind::FollowsWhenEqual { body, next } })
    };
    // PUSH sel, [DUP], then the comparison.
    let test = k + 1 + usize::from(matches!(op_at(k + 1), Some(0x80..=0x8f)));
    match op_at(test) {
        Some(0x14) => match jumps(test + 1) {
            Some(body) => Some(Comparison { selector, jumpi: test + 2, kind: Kind::JumpsWhenEqual { body } }),
            // EQ, ISZERO
            None if width == 4 && op_at(test + 1) == Some(0x15) => follows(test + 2),
            None => None,
        },
        // SUB or XOR: not zero, so not equal.
        Some(0x03 | 0x18) if width == 4 => follows(test + 1),
        Some(0x10 | 0x11) if width == 4 => jumps(test + 1).map(|other| Comparison { selector, jumpi: test + 2, kind: Kind::Split { other } }),
        // Vyper also loads the selector from memory: PUSH sel, PUSH1 0, MLOAD, EQ, ISZERO …
        Some(_) if width == 4 => {
            let load = ins.get(k + 1).is_some_and(|p| (p.op == 0x5f || is_push(p.op)) && imm_u64(code, p) == Some(0));
            (load && (k + 2..k + 5).map(op_at).eq([Some(0x51), Some(0x14), Some(0x15)])).then(|| follows(k + 5)).flatten()
        }
        _ => None,
    }
}

/// Where the comparisons are that run from `ins[start]` on, in code order. `None` when the
/// destinations are not this code's (creation code, whose runtime part is moved before it runs) or
/// no comparison is reached.
pub(super) fn reached(code: &[u8], ins: &[Ins], start: usize, index_of: &dyn Fn(usize) -> Option<usize>) -> Option<Vec<usize>> {
    let landing = |offset: usize| index_of(offset).filter(|&t| ins.get(t).is_some_and(|i| i.op == 0x5b));
    let mut found = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut paths = vec![start];
    // Branches met before any comparison: a check of the call's size or payment.
    let mut early = Vec::new();
    while let Some(mut k) = paths.pop().or_else(|| if found.is_empty() { early.pop() } else { None }) {
        let mut guard = false;
        while let Some(i) = ins.get(k)
            && seen.insert(k)
        {
            if let Some(c) = comparison(code, ins, k) {
                found.insert(k);
                k = match c.kind {
                    Kind::JumpsWhenEqual { body } => landing(body).map(|_| c.jumpi + 1)?,
                    Kind::FollowsWhenEqual { next, .. } => landing(next)?,
                    Kind::Split { other } => {
                        paths.push(landing(other)?);
                        c.jumpi + 1
                    }
                };
                continue;
            }
            k = match i.op {
                0x00 | 0xf3 | 0xfd | 0xfe | 0xff => break,
                0x56 => match jump_destination(code, ins, k, index_of) {
                    Some(t) if ins.get(t).is_some_and(|i| i.op == 0x5b) => t,
                    _ => break,
                },
                // Vyper refuses payments once, after the functions that take them.
                0x34 if !found.is_empty() && rejects_value(code, ins, k, index_of) => {
                    guard = true;
                    k + 1
                }
                0x57 if guard => {
                    guard = false;
                    paths.extend(jump_destination(code, ins, k, index_of));
                    k + 1
                }
                // After the comparisons comes the fallback, whose branches are its own.
                0x57 if !found.is_empty() => break,
                0x57 => {
                    early.extend(jump_destination(code, ins, k, index_of));
                    k + 1
                }
                _ => k + 1,
            };
        }
    }
    (!found.is_empty()).then(|| found.into_iter().collect())
}
