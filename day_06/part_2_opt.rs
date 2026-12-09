#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_06_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so a
// normal run reads through one 4 KiB page.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
#[allow(unused)]
mod aoc;

// Part 2 (rule reconstructed from public solutions, see part_2.rs): place
// the s x s grid so that lights 1, 2 and 3 sit on their anchors in one of
// the 8 orientations; the answer is light 2026's position, "x,y".
//
// Parsing is part 1's (part_1_opt.rs): an adjacency table of each light's
// up to four neighbours, a fast path for IDs up to MAX_FAST and a general
// one, hashed, for any others. Then only the four lights' grid positions
// are worked out, no search: from each, walk straight on (the neighbour
// that shares no neighbour with the previous light but the current one)
// until the boundary, d steps; then walk the boundary once from a corner,
// noting where each walk landed. Landing on side k at t steps from its
// first corner puts a light d steps in from (t, 0), (s - 1, t), ... of
// that side, all in the frame the boundary walk sets. Compared with the
// anchors' offsets in each of the 8 orientations, those give the answer.

const SLOTS: usize = 1 << 16;
const MAX_FAST: u64 = SLOTS as u64 - 2;

// ---- The fast table.

const LANES: u64 = 0x0001_0001_0001_0001;

// Whether a u16 lane of x is zero. (Which lanes it flags is inexact, a
// borrow can flag the lane above a zero one, but whether any is isn't.)
#[inline(always)]
fn has_zero16(x: u64) -> bool {
    x.wrapping_sub(LANES) & !x & 0x8000_8000_8000_8000 != 0
}

// Adds b (nonzero) to slot a's neighbours, unless it is there already:
// shifted in at lane 0, so the taken lanes are always the low ones. (A
// fifth neighbour, in a broken input, pushes out the first.)
//
// SAFETY: t[a] in bounds.
#[inline(always)]
unsafe fn insert(t: *mut u64, a: usize, b: u64) {
    unsafe {
        let w = *t.add(a);
        // Empty lanes are 0, so only a lane holding b matches.
        *t.add(a) = if has_zero16(w ^ b * LANES) { w } else { w << 16 | b };
    }
}

// The number decoder, a 64-byte block at a time: `block` returns the
// block's digit mask (bit k set iff p[k] is a digit) and '-' mask, and
// sets vals[k] to the value of the digits ending at p[k] (the last 4 of
// them; 0 if p[k] is no digit). Input bytes are digits, '-', ',', '\n' or
// '\r' (and 0 in the pads): of those, only digits have bit 4 set.
//
// On wasm, all 64 at once, in u16 lanes: with a_k the digit at k (0 for a
// non-digit), two steps of a_k += 10^w * a_{k-w} (w = 1, then 2), each
// only where k - w + 1..=k are all digits. The state carries the previous
// block's last 8 lanes.
#[cfg(target_arch = "wasm32")]
struct Dec {
    a0: core::arch::wasm32::v128,
    p0: core::arch::wasm32::v128,
    a1: core::arch::wasm32::v128,
}

#[cfg(target_arch = "wasm32")]
impl Dec {
    #[target_feature(enable = "simd128")]
    #[inline]
    fn new() -> Dec {
        use core::arch::wasm32::*;
        Dec { a0: u64x2_splat(0), p0: u64x2_splat(0), a1: u64x2_splat(0) }
    }

    // SAFETY: p[..64] readable, vals[..64] writable.
    #[target_feature(enable = "simd128")]
    #[inline]
    unsafe fn block(&mut self, p: *const u8, vals: *mut u16) -> (u64, u64) {
        use core::arch::wasm32::*;
        // u16 lanes of (prev, cur) moved up by 1 or 2, prev's top coming in.
        let sh1 = |a, b| i8x16_shuffle::<14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29>(a, b);
        let sh2 = |a, b| i8x16_shuffle::<12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27>(a, b);
        // Written out four times (LLVM kept a loop, and Cranelift spills
        // and reloads every vector constant at a loop's back edge).
        let mut quarter = |q: usize| {
            let v = unsafe { v128_load(p.add(16 * q).cast()) };
            let m = i8x16_eq(v128_and(v, u8x16_splat(0x10)), u8x16_splat(0x10));
            let d = (i8x16_bitmask(m) as u64) << (16 * q);
            let h = (i8x16_bitmask(i8x16_eq(v, u8x16_splat(b'-'))) as u64) << (16 * q);
            let dv = v128_and(v128_and(v, u8x16_splat(0x0f)), m);
            for half in 0..2 {
                let (a0, p0) = if half == 0 {
                    (u16x8_extend_low_u8x16(dv), i16x8_extend_low_i8x16(m))
                } else {
                    (u16x8_extend_high_u8x16(dv), i16x8_extend_high_i8x16(m))
                };
                let a1 = i16x8_add(a0, v128_and(p0, i16x8_mul(sh1(self.a0, a0), i16x8_splat(10))));
                let p1 = v128_and(p0, sh1(self.p0, p0));
                let a2 = i16x8_add(a1, v128_and(p1, i16x8_mul(sh2(self.a1, a1), i16x8_splat(100))));
                unsafe { v128_store(vals.add(16 * q + 8 * half).cast(), a2) };
                (self.a0, self.p0, self.a1) = (a0, p0, a1);
            }
            (d, h)
        };
        let (d0, h0) = quarter(0);
        let (d1, h1) = quarter(1);
        let (d2, h2) = quarter(2);
        let (d3, h3) = quarter(3);
        let (d, h) = (d0 | d1 | d2 | d3, h0 | h1 | h2 | h3);
        (d, h)
    }
}

// Natively, one byte at a time.
#[cfg(not(target_arch = "wasm32"))]
struct Dec(u32);

#[cfg(not(target_arch = "wasm32"))]
impl Dec {
    fn new() -> Dec {
        Dec(0)
    }

    unsafe fn block(&mut self, p: *const u8, vals: *mut u16) -> (u64, u64) {
        let (mut d, mut h) = (0, 0);
        for k in 0..64 {
            let c = unsafe { *p.add(k) };
            let digit = c >> 4 & 1 != 0;
            self.0 = if digit { (self.0 * 10 + (c & 15) as u32) % 10000 } else { 0 };
            d |= (digit as u64) << k;
            h |= ((c == b'-') as u64) << k;
            unsafe { *vals.add(k) = self.0 as u16 };
        }
        (d, h)
    }
}

// The number whose last digit is at p, for blocks with longer numbers
// than vals holds. From the 8 bytes ending at p (the first at the lowest
// address), everything up to the last non-digit is cleared, leaving
// leading zeros. 2^32 (over MAX_FAST) if it has more than 7 characters.
//
// SAFETY: p[-7..=0] readable.
#[inline]
unsafe fn decode(p: *const u8) -> u64 {
    let x = u64::from_le(unsafe { p.sub(7).cast::<u64>().read_unaligned() });
    let nd = !x & 0x1010_1010_1010_1010;
    if nd == 0 {
        return 1 << 32;
    }
    // Wrapping: callers may decode at a non-digit and drop the result.
    let v = x & 0x0f0f_0f0f_0f0f_0f0f & (!0u64).wrapping_shl(67 - nd.leading_zeros());
    let v = (v * 10 + (v >> 8)) & 0x00ff_00ff_00ff_00ff;
    let v = (v * 100 + (v >> 16)) & 0x0000_ffff_0000_ffff;
    (v * 10000 + (v >> 32)) & 0xffff_ffff
}

// Parses the lines in buf[..m] (from a line start to just past a '\n', or
// to the end of the input) into t. Returns false, part way, at a number it
// can't take.
//
// SAFETY: buf[-8..0] readable, non-digits; buf[m..m + 65] readable, not
// digits or '-'; t[..SLOTS] and vals[..64] writable.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn lines(buf: *const u8, m: usize, t: *mut u64, vals: *mut u16) -> bool {
    // The slot of the last line's light in the blocks before.
    let mut last = 0;
    let mut dec = Dec::new();
    // The previous block's digit mask.
    let mut prev = 0;
    let mut i = 0;
    while i < m {
        unsafe {
            let (d, h) = dec.block(buf.add(i), vals);
            let next = *buf.add(i + 64);
            // Last digits: a digit followed by a non-digit; lights' are
            // followed by '-'.
            let mut e = d & !(d >> 1 | ((next >> 4 & 1) as u64) << 63);
            if m - i < 64 {
                e &= (1 << (m - i)) - 1;
            }
            let ids = e & (h >> 1 | ((next == b'-') as u64) << 63);
            // A run of 5 or more digits ending here: vals can't hold it.
            let c = (d as u128) << 64 | prev as u128;
            let c = c & c << 1;
            let c = c & c << 2;
            let long = (c & c << 1) >> 64 != 0;
            prev = d;
            if long {
                if !connect::<true>(t, ids, e & !ids, &mut last, |k| decode(buf.add(i + k))) {
                    return false;
                }
            } else {
                connect::<false>(t, ids, e & !ids, &mut last, |k| *vals.add(k) as u64);
            }
        }
        i += 64;
    }
    true
}

// Links the connections whose last digits are at `nbs` (bits of a block)
// to their lines' lights: each to the last light before it in `ids`, or
// to `last` if none. Then sets `last` to the block's last light. `val(k)`
// is the number ending at k; with CHECK, it may be too big, and then this
// returns false, part way.
//
// SAFETY: t[..SLOTS] writable; `val` gives at most MAX_FAST without CHECK.
#[inline(always)]
unsafe fn connect<const CHECK: bool>(t: *mut u64, ids: u64, mut nbs: u64, last: &mut u64, val: impl Fn(usize) -> u64) -> bool {
    // Up to four connections a round: each loop round costs an epoch
    // check (and Cranelift's spills). Against 4, one a round ran 7% more
    // x86 instructions in all, 2 a round 2%, 8 or 16 13% (LLVM keeps the
    // inner loop then).
    while nbs != 0 {
        for _ in 0..4 {
            let bit = nbs & nbs.wrapping_neg();
            let k = nbs.trailing_zeros() as usize;
            nbs &= nbs - 1;
            let before = ids & (bit - 1);
            let a = val(63 - (before | 1).leading_zeros() as usize) + 1;
            let a = if before != 0 { a } else { *last };
            let b = val(k) + 1;
            if CHECK && (a > MAX_FAST + 1) | (b > MAX_FAST + 1) {
                return false;
            }
            unsafe {
                insert(t, a as usize, b);
                insert(t, b as usize, a);
            }
            if nbs == 0 {
                break;
            }
        }
    }
    if ids != 0 {
        *last = val(63 - ids.leading_zeros() as usize) + 1;
        if CHECK && *last > MAX_FAST + 1 {
            return false;
        }
    }
    true
}

// Where the unfinished line at the end of buf[..n] starts: one past the
// last '\n', or 0.
//
// SAFETY: buf[..n] readable.
#[inline]
unsafe fn last_start(buf: *const u8, n: usize) -> usize {
    let mut m = n;
    while m > 0 && unsafe { *buf.add(m - 1) } != b'\n' {
        m -= 1;
    }
    m
}

// Bytes kept readable past the data in the read buffer.
const PAD: usize = 65;

// Reads stdin through `read` (fd_read-like: fills up to len bytes at p,
// returns how many, 0 at the end) into buf, up to cap bytes at a time, and
// parses its complete lines into t. If the fast path can't take the input,
// hands what buf holds (buf[..n], from a line start) to `rest`, which
// reads the rest and answers.
//
// SAFETY: buf[-8..0] readable, non-digits; buf[..cap + PAD] writable;
// t[..SLOTS] writable, zero; vals[..64] writable; `read` writes only
// within the range it is given and returns at most len.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn solve(
    buf: *mut u8,
    cap: usize,
    t: *mut u64,
    vals: *mut u16,
    mut read: impl FnMut(*mut u8, usize) -> usize,
    rest: impl FnOnce(*const u8, usize, *const u64) -> u64,
) -> u64 {
    let mut keep = 0;
    loop {
        unsafe {
            let got = read(buf.add(keep), cap - keep);
            let n = keep + got;
            buf.add(n).write_bytes(0, PAD);
            // Complete lines only, but at the end everything.
            let m = if got == 0 { n } else { last_start(buf, n) };
            if !lines(buf, m, t, vals) || n - m > cap / 2 {
                return rest(buf, n, t);
            }
            if got == 0 {
                break;
            }
            keep = n - m;
            core::ptr::copy(buf.add(m), buf, keep);
        }
    }
    // Slots are IDs + 1. A light with no connections isn't in the grid.
    let targets = LIGHTS.map(|id| {
        let v = id + 1;
        if unsafe { *t.add(v as usize) } == 0 {
            bad();
        }
        v
    });
    let [v0, v1, v2, v3] = targets;
    place(Grid { t, adj: core::ptr::null() }, v0, v1, v2, v3, SLOTS as u32)
}

// ---- The walk.

// The adjacency lists: the fast table (adj null) or the general path's.
// One type for both, so `place` has two callers (wasm-opt inlines a
// function with one into `_start`, where its loop ran out of registers).
// Two pointers, so it is passed in registers (a third word, a slice's
// length, can send it through the shadow stack).
#[derive(Clone, Copy)]
struct Grid {
    t: *const u64,
    adj: *const [u32; 4],
}

impl Grid {
    // Node v's neighbours (nonzero) from the front, then zeros.
    #[inline(always)]
    fn nb(self, v: u32) -> [u32; 4] {
        // SAFETY: t has SLOTS entries and v is 0 or a slot from it; adj
        // has an entry for every node, and v is 0 or a node from it.
        unsafe {
            if self.adj.is_null() {
                let w = *self.t.add(v as usize & (SLOTS - 1));
                [w as u16 as u32, (w >> 16) as u16 as u32, (w >> 32) as u16 as u32, (w >> 48) as u32]
            } else {
                *self.adj.add(v as usize)
            }
        }
    }

    // Lists fill from the front, so: v has 4 neighbours.
    #[inline(always)]
    fn full(self, v: u32) -> bool {
        self.nb(v)[3] != 0
    }
}

// Not a square grid (the reference panics on what reaches this).
#[cold]
fn bad() -> ! {
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    panic!("not a square grid");
}

// The light after c going straight on from p: the neighbour of c other
// than p that shares no neighbour with p but c (one to the side shares
// the fourth corner of a square).
#[inline(always)]
fn straight(g: Grid, p: u32, c: u32) -> u32 {
    let np = g.nb(p);
    'x: for x in g.nb(c) {
        if x == 0 || x == p {
            continue;
        }
        for y in g.nb(x) {
            if y != 0 && y != c && np.contains(&y) {
                continue 'x;
            }
        }
        return x;
    }
    bad()
}

// Where walking straight on from v first reaches the boundary, and in how
// many steps: v and 0 if v is on it. `limit` bounds the walk. (Packed as
// node | steps << 32: a pair would go through the shadow stack.)
fn to_edge(g: Grid, v: u32, limit: u32) -> u64 {
    if !g.full(v) {
        return v as u64;
    }
    let (mut p, mut c, mut d) = (v, g.nb(v)[0], 1);
    while g.full(c) {
        (p, c) = (c, straight(g, p, c));
        d += 1;
        if d > limit {
            bad();
        }
    }
    c as u64 | (d as u64) << 32
}

// to_edge on the fast table, with SIMD for the straight-on test: a
// neighbour x of c is to the side iff t[x] holds one of p's neighbours
// other than c. t[x] goes into both halves of a vector, p's four
// neighbours into two (each in 4 lanes), so two compares do all 16 pairs;
// c's lane in t[x] is zeroed first (p's neighbours are all nonzero, as p
// has four).
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
unsafe fn to_edge_fast(t: *const u64, v: u32, limit: u32) -> u64 {
    use core::arch::wasm32::*;
    // SAFETY (all loads): slots are < SLOTS.
    let w = |x: u32| unsafe { *t.add(x as usize) };
    let ws = |x: u32| unsafe { v128_load64_splat(t.add(x as usize).cast()) };
    if w(v) >> 48 == 0 {
        return v as u64;
    }
    let (mut p, mut c, mut d) = (v, w(v) as u16 as u32, 1);
    loop {
        let wc = w(c);
        if wc >> 48 == 0 {
            break;
        }
        let pv = ws(p);
        let lo = i16x8_shuffle::<0, 0, 0, 0, 1, 1, 1, 1>(pv, pv);
        let hi = i16x8_shuffle::<2, 2, 2, 2, 3, 3, 3, 3>(pv, pv);
        let cv = i16x8_splat(c as i16);
        let side = |x: u32| {
            let a = ws(x);
            let a = v128_andnot(a, i16x8_eq(a, cv));
            v128_any_true(v128_or(i16x8_eq(a, lo), i16x8_eq(a, hi)))
        };
        // c's neighbours but p: two to the side, one straight on (taken
        // untested if the first two are sides).
        let (x0, x1, x2, x3) = (wc as u16 as u32, (wc >> 16) as u16 as u32, (wc >> 32) as u16 as u32, (wc >> 48) as u32);
        let (y0, y1, y2) = if x0 == p {
            (x1, x2, x3)
        } else if x1 == p {
            (x0, x2, x3)
        } else if x2 == p {
            (x0, x1, x3)
        } else {
            (x0, x1, x2)
        };
        let next = if !side(y0) {
            y0
        } else if !side(y1) {
            y1
        } else {
            y2
        };
        (p, c) = (c, next);
        d += 1;
        if d > limit {
            bad();
        }
    }
    c as u64 | (d as u64) << 32
}

// The answer (packed) from the nodes v0..v3 of the four `LIGHTS`: their
// grid positions, in one frame, compared with the anchors. A function of
// its own, so the walks don't compete for registers with all of `_start`
// (they spilled), and all in scalars: an array indexed in a loop, or a
// returned pair, would live on the shadow stack, a page of its own.
//
// The frame: light 1's walk landed on b0, at (0, 0); going round the
// boundary from there starts along +x, the inside on the left (+y; if it
// is really on the right, the frame is mirrored, which `frame` allows
// for), turning left at each corner, until it has passed the other
// walks' landings: a light d steps in from a landing passed at (x, y)
// heading (dx, dy) is at (x - d dy, y + d dx).
#[inline(never)]
fn place(g: Grid, v0: u32, v1: u32, v2: u32, v3: u32, limit: u32) -> u64 {
    // Each walk's landing and steps, kept packed until here (a closure
    // returning a pair can go through the shadow stack).
    #[inline(always)]
    fn edge(g: Grid, v: u32, limit: u32) -> u64 {
        #[cfg(target_arch = "wasm32")]
        if g.adj.is_null() {
            return unsafe { to_edge_fast(g.t, v, limit) };
        }
        to_edge(g, v, limit)
    }
    let (e0, e1, e2, e3) = (edge(g, v0, limit), edge(g, v1, limit), edge(g, v2, limit), edge(g, v3, limit));
    let ((b0, d0), (b1, d1), (b2, d2), (b3, d3)) =
        ((e0 as u32, (e0 >> 32) as i64), (e1 as u32, (e1 >> 32) as i64), (e2 as u32, (e2 >> 32) as i64), (e3 as u32, (e3 >> 32) as i64));
    // Round the boundary: (x, y) heading (dx, dy) was where the walk
    // stood at step `from` (the start or the last corner), so step i is
    // at (x, y) + (i - from) (dx, dy). The inner loop only steps on to
    // the next corner or landing; the outer one deals with them (a landing
    // found is set to NONE, which no node is).
    const NONE: u32 = u32::MAX;
    let (mut b1, mut b2, mut b3) = (b1, b2, b3);
    let (mut q1, mut q2, mut q3) = ((0, 0), (0, 0), (0, 0));
    let (mut x, mut y, mut dx, mut dy, mut from) = (0i64, 0i64, 1i64, 0i64, 0u32);
    let (mut p, mut c, mut l, mut i) = (0, b0, g.nb(b0), 0u32);
    let lim = limit.min(0xffff);
    loop {
        let n = (i - from) as i64;
        let at = |d: i64| (x + n * dx - d * dy, y + n * dy + d * dx);
        if c == b1 {
            (q1, b1) = (at(d1), NONE);
        }
        if c == b2 {
            (q2, b2) = (at(d2), NONE);
        }
        if c == b3 {
            (q3, b3) = (at(d3), NONE);
        }
        if b1 & b2 & b3 == NONE {
            break;
        }
        if i > 0 && l[2] == 0 {
            // A corner: turn left.
            (x, y, from) = (x + n * dx, y + n * dy, i);
            (dx, dy) = (-dy, dx);
        }
        loop {
            // The next light round: c's neighbours but p are the next and
            // one inside (none at a corner; at the start, p = 0 and either
            // way round will do).
            let (y0, y1) = if l[0] == p {
                (l[1], l[2])
            } else if l[1] == p {
                (l[0], l[2])
            } else {
                (l[0], l[1])
            };
            (p, c) = (c, if y1 == 0 || !g.full(y0) { y0 } else { y1 });
            l = g.nb(c);
            i += 1;
            if c == b0 || i > lim {
                bad();
            }
            if (l[2] == 0) | (c == b1) | (c == b2) | (c == b3) {
                break;
            }
        }
    }
    pack(frame((0, d0), q1, q2, q3))
}

// The answer as two i32s in a u64 (a pair would go through the shadow
// stack). Positions are within a few side lengths of the anchors, and the
// side is under 1024 for a 1 MiB input.
fn pack((x, y): (i64, i64)) -> u64 {
    x as u32 as u64 | (y as u32 as u64) << 32
}

fn unpack(a: u64) -> (i64, i64) {
    (a as u32 as i32 as i64, (a >> 32) as u32 as i32 as i64)
}

// Lights 1, 2 and 3 (the anchors) and 2026 (the answer).
const LIGHTS: [u32; 4] = [1, 2, 3, 2026];
const ANCHORS: [(i64, i64); 3] = [(47, 30), (29, 59), (56, 35)];

// Light 2026's position in the anchors' frame, from the four lights'
// positions in any frame. Exactly one orientation must fit (with these
// anchors at most one can: the two offsets from light 1 aren't parallel).
#[inline(always)]
fn frame(p0: (i64, i64), p1: (i64, i64), p2: (i64, i64), p3: (i64, i64)) -> (i64, i64) {
    let rel = |p: (i64, i64)| (p.0 - p0.0, p.1 - p0.1);
    let (r1, r2, r3) = (rel(p1), rel(p2), rel(p3));
    let (a1, a2) = ((ANCHORS[1].0 - ANCHORS[0].0, ANCHORS[1].1 - ANCHORS[0].1), (ANCHORS[2].0 - ANCHORS[0].0, ANCHORS[2].1 - ANCHORS[0].1));
    let (mut fits, mut answer) = (0, (0, 0));
    for o in 0..8 {
        // Swap the axes or not, then flip each or not.
        let turn = |(x, y): (i64, i64)| {
            let (x, y) = if o & 4 != 0 { (y, x) } else { (x, y) };
            (if o & 2 != 0 { -x } else { x }, if o & 1 != 0 { -y } else { y })
        };
        if turn(r1) == a1 && turn(r2) == a2 {
            fits += 1;
            let (x, y) = turn(r3);
            answer = (ANCHORS[0].0 + x, ANCHORS[0].1 + y);
        }
    }
    if fits != 1 {
        bad();
    }
    answer
}

// ---- The general path: any IDs (up to u32), hashed to dense nodes 1..=n.

// For `len` bytes of text: the adjacency table's length (nodes + 1, as
// node 0 is a dummy) and the hash table's size. Every number may be a new light, and
// so may every light of the fast table.
fn general_sizes(len: usize) -> (usize, usize) {
    let nodes = len / 2 + 1 + SLOTS;
    (nodes + 1, (2 * nodes).next_power_of_two())
}

struct General<'a> {
    // Hash table: an ID and its node (0: empty slot).
    keys: &'a mut [u32],
    vals: &'a mut [u32],
    adj: &'a mut [[u32; 4]],
    n: u32,
}

impl General<'_> {
    // The hash slot holding id, or the empty one where it would go.
    fn slot(&self, id: u32) -> usize {
        let mask = self.keys.len() - 1;
        let mut h = ((id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & mask;
        while self.vals[h] != 0 && self.keys[h] != id {
            h = (h + 1) & mask;
        }
        h
    }

    fn node(&mut self, id: u32) -> u32 {
        let h = self.slot(id);
        if self.vals[h] == 0 {
            self.n += 1;
            (self.keys[h], self.vals[h]) = (id, self.n);
        }
        self.vals[h]
    }

    fn link(&mut self, a: u32, b: u32) {
        for (u, v) in [(a, b), (b, a)] {
            let l = &mut self.adj[u as usize];
            if !l.contains(&v) {
                if let Some(e) = l.iter_mut().find(|e| **e == 0) {
                    *e = v;
                }
            }
        }
    }
}

// The answer from the fast table t and the text after what it holds (from
// a line start), in zeroed tables of the sizes general_sizes gives.
fn general(text: &[u8], t: &[u64], keys: &mut [u32], vals: &mut [u32], adj: &mut [[u32; 4]]) -> u64 {
    let mut g = General { keys, vals, adj, n: 0 };
    for (slot, &w) in t.iter().enumerate().skip(1) {
        if w != 0 {
            let a = g.node(slot as u32 - 1);
            for k in 0..4 {
                let b = (w >> (16 * k)) as u16 as u32;
                if b != 0 {
                    let b = g.node(b - 1);
                    g.link(a, b);
                }
            }
        }
    }
    // As in `lines`: a number followed by '-' is a line's light.
    let (mut cur, mut v, mut digits) = (0, 0u64, false);
    for (i, &c) in text.iter().enumerate() {
        if c.is_ascii_digit() {
            v = v.wrapping_mul(10).wrapping_add((c - b'0') as u64);
            digits = true;
        }
        if digits && (i + 1 == text.len() || !text[i + 1].is_ascii_digit()) {
            let x = g.node(v as u32);
            if text.get(i + 1) == Some(&b'-') {
                cur = x;
            } else {
                g.link(cur, x);
            }
            (v, digits) = (0, false);
        }
    }
    let n = g.n;
    let targets = LIGHTS.map(|id| match g.vals[g.slot(id)] {
        0 => bad(),
        v => v,
    });
    let [v0, v1, v2, v3] = targets;
    place(Grid { t: core::ptr::null(), adj: g.adj.as_ptr() }, v0, v1, v2, v3, n)
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    // Reads of uneven sizes, so lines get split between them.
    const SIZES: [usize; 8] = [4000, 1, 7, 100, 64, 63, 65, 3000];
    const CAP: usize = 4096 - 192 - PAD;
    let pos = core::cell::Cell::new(0);
    let mut k = 0;
    let mut mem = vec![0u8; 8 + CAP + PAD];
    let mut t = vec![0u64; SLOTS];
    let mut vals = [0u16; 64];
    let answer = unsafe {
        solve(
            mem.as_mut_ptr().add(8),
            CAP,
            t.as_mut_ptr(),
            vals.as_mut_ptr(),
            |p, len| {
                let n = len.min(SIZES[k % SIZES.len()]).min(input.len() - pos.get());
                k += 1;
                core::ptr::copy_nonoverlapping(input[pos.get()..].as_ptr(), p, n);
                pos.set(pos.get() + n);
                n
            },
            |b, n, t| {
                let mut text: Vec<u8> = core::slice::from_raw_parts(b, n).to_vec();
                text.extend_from_slice(&input[pos.get()..]);
                let (nodes, cap) = general_sizes(text.len());
                general(
                    &text,
                    core::slice::from_raw_parts(t, SLOTS),
                    &mut vec![0; cap],
                    &mut vec![0; cap],
                    &mut vec![[0; 4]; nodes],
                )
            },
        )
    };
    let (x, y) = unpack(answer);
    println!("{x},{y}");
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{PAD, SLOTS, general, general_sizes, solve, unpack};
    use core::arch::wasm32::*;

    #[repr(C)]
    struct Iovec {
        buf: *const u8,
        len: usize,
    }

    #[link(wasm_import_module = "wasi_snapshot_preview1")]
    unsafe extern "C" {
        fn fd_read(fd: u32, iovs: *const Iovec, iovs_len: usize, nread: *mut usize) -> u16;
        fn fd_write(fd: u32, iovs: *const Iovec, iovs_len: usize, nwritten: *mut usize) -> u16;
    }

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics (and the stack below them).
        static __heap_base: u8;
    }

    // The board caps input at 1 MiB; anything longer traps.
    const CAP: usize = 1 << 20;
    const PAGE: usize = 65536;

    // The read buffer: the rest of State's page.
    const BUF: usize = 4096 - 192;

    // All state but the table in one page-aligned static, the read buffer
    // last, so a normal run touches this page and the table's pages in
    // use. Fresh memory is zero: no data segment. `pre` stays zero: the
    // non-digits `decode` may read before the buffer.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer: two i64s (up to 20 characters each), ',' and '\n'.
        out: [u8; 44],
        vals: [u16; 64],
        pre: [u8; 8],
        buf: [u8; BUF],
    }
    const _: () = assert!(core::mem::size_of::<State>() == 4096);
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 44], vals: [0; 64], pre: [0; 8], buf: [0; BUF] };

    #[repr(C, align(4096))]
    struct Table([u64; SLOTS]);
    static mut T: Table = Table([0; SLOTS]);

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error traps.
    #[inline(always)]
    fn syscall(
        f: unsafe extern "C" fn(u32, *const Iovec, usize, *mut usize) -> u16,
        fd: u32,
        buf: *const u8,
        len: usize,
    ) -> usize {
        // SAFETY: iov and nio are only used here, single-threaded, through
        // raw pointers; WASI writes nio on success, and an error traps.
        unsafe {
            let iov = &raw mut ST.iov;
            let nio = &raw mut ST.nio;
            iov.write(Iovec { buf, len });
            if f(fd, iov, 1, nio) != 0 {
                unreachable();
            }
            *nio
        }
    }

    // Grows memory until its first `end` bytes exist.
    fn reach(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            unreachable();
        }
    }

    // The general path: buf[..n] and the rest of the input go past the
    // statics (memory grown as it fills), then its tables. Rare, so it may
    // touch pages freely.
    #[inline(never)]
    fn rest(buf: *const u8, n: usize, t: *const u64) -> u64 {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate. Memory there is still zero.
        let base = (&raw const __heap_base).expose_provenance();
        let big: *mut u8 = core::ptr::with_exposed_provenance_mut(base);
        reach(base + n);
        // SAFETY: big[..n] exists now and is no static; buf is ST.buf.
        unsafe { core::ptr::copy_nonoverlapping(buf, big, n) };
        let mut len = n;
        loop {
            if len > CAP {
                unreachable();
            }
            reach(base + len + 1);
            let room = memory_size(0) * PAGE - (base + len);
            // SAFETY: big[len..len + room] is inside memory, past the statics.
            let got = syscall(fd_read, 0, unsafe { big.add(len) }, room.min(CAP + 1 - len));
            if got == 0 {
                break;
            }
            len += got;
        }
        let (nodes, cap) = general_sizes(len);
        let at = |off: usize| (base + off + 15) & !15;
        let keys = at(len);
        let vals = at(keys - base + 4 * cap);
        let adj = at(vals - base + 4 * cap);
        reach(adj + 16 * nodes);
        // SAFETY: all inside memory, past the text, disjoint, zero (never
        // written before), aligned.
        unsafe {
            use core::slice::{from_raw_parts, from_raw_parts_mut};
            let p = |a: usize| core::ptr::with_exposed_provenance_mut::<u8>(a);
            general(
                from_raw_parts(big, len),
                from_raw_parts(t, SLOTS),
                from_raw_parts_mut(p(keys).cast(), cap),
                from_raw_parts_mut(p(vals).cast(), cap),
                from_raw_parts_mut(p(adj).cast(), nodes),
            )
        }
    }

    // Writes n's digits (and a '-') backwards, ending before out[*i].
    //
    // SAFETY: out[*i - 20..*i] writable.
    #[inline(always)]
    unsafe fn digits(out: *mut u8, i: &mut usize, n: i64) {
        let mut u = n.unsigned_abs();
        loop {
            *i -= 1;
            unsafe { out.add(*i).write(b'0' + (u % 10) as u8) };
            u /= 10;
            if u == 0 {
                break;
            }
        }
        if n < 0 {
            *i -= 1;
            unsafe { out.add(*i).write(b'-') };
        }
    }

    fn answer(a: u64) {
        let (x, y) = unpack(a);
        // SAFETY: out is only used here, through raw pointers; "x,y\n" fits
        // in 2 * 20 + 2 bytes, written from out[42] down.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 42;
        unsafe {
            out.add(42).write(b'\n');
            digits(out, &mut i, y);
            i -= 1;
            out.add(i).write(b',');
            digits(out, &mut i, x);
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 43 - i;
        while left != 0 {
            let n = syscall(fd_write, 1, p, left);
            if n == 0 || n > left {
                unreachable();
            }
            // SAFETY: n <= left.
            p = unsafe { p.add(n) };
            left -= n;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let t = (&raw mut T).cast::<u64>();
        let answer_ = unsafe {
            solve(
                buf,
                BUF - PAD,
                t,
                (&raw mut ST.vals).cast(),
                |p, len| {
                    let n = syscall(fd_read, 0, p, len);
                    if n > len {
                        unreachable();
                    }
                    n
                },
                rest,
            )
        };
        answer(answer_);
    }
}
