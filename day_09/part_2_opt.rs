#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_09_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// input is read straight into the buffer the solve works on.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// Part 2: the single-loop rule (see `joins`) on top of part 1.
const LOOP: bool = true;

// The board as bitsets, one bit per column, nw u64 words per row (bits w
// and up are padding, treated as obstructions). Each row r has a block of
// four bitsets: HY/HN, the sides between (r, c) and (r, c + 1) known to
// connect / known not to; VY/VN, the same for (r, c) and (r + 1, c). A
// virtual row -1 (block 0) and the last row have every side below them
// known not to connect. A tile's four sides are then: up, VY/VN of the row
// above; right, HY/HN bit c; down, VY/VN; left, HY/HN bit c - 1.
//
// The reference's deduction (a damaged tile takes the one shape that fits
// its neighbours) is then: a tile with two known connections has no
// others, and one with two known non-connections connects on its other
// two sides. A row is worked on whole, bit-parallel, until nothing in it
// changes; rows are swept down and up, skipping those with nothing new.

const ONES: u64 = !0;

#[cold]
fn bad() -> ! {
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    panic!("invalid board");
}

// Part 2's path ends, tile indices: u16 while the tiles r * (w + 1) + c
// fit, u32 otherwise.
trait End: Copy {
    unsafe fn ld(p: *const Self) -> usize;
    unsafe fn st(p: *mut Self, v: usize);
    // p[i] = i for i < n.
    unsafe fn iota(p: *mut Self, n: usize) {
        for i in 0..n {
            unsafe { Self::st(p.add(i), i) };
        }
    }
}
impl End for u16 {
    #[inline(always)]
    unsafe fn ld(p: *const Self) -> usize {
        unsafe { *p as usize }
    }
    #[inline(always)]
    unsafe fn st(p: *mut Self, v: usize) {
        unsafe { *p = v as u16 }
    }
    #[cfg(target_arch = "wasm32")]
    unsafe fn iota(p: *mut Self, n: usize) {
        unsafe { iota16(p, n) }
    }
}

// u16 iota, 32 at a time (p has room for n rounded up to 32).
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
unsafe fn iota16(p: *mut u16, n: usize) {
    use core::arch::wasm32::*;
    let mut v = u16x8(0, 1, 2, 3, 4, 5, 6, 7);
    let mut i = 0;
    while i < n {
        unsafe {
            v128_store(p.add(i).cast(), v);
            v128_store(p.add(i + 8).cast(), u16x8_add(v, u16x8_splat(8)));
            v128_store(p.add(i + 16).cast(), u16x8_add(v, u16x8_splat(16)));
            v128_store(p.add(i + 24).cast(), u16x8_add(v, u16x8_splat(24)));
        }
        v = u16x8_add(v, u16x8_splat(32));
        i += 32;
    }
}
impl End for u32 {
    #[inline(always)]
    unsafe fn ld(p: *const Self) -> usize {
        unsafe { *p as usize }
    }
    #[inline(always)]
    unsafe fn st(p: *mut Self, v: usize) {
        unsafe { *p = v as u32 }
    }
}

// Marks row r (if there is one) as maybe having something new.
//
// SAFETY: dirty[..h] writable.
#[inline(always)]
unsafe fn mark(dirty: *mut u8, h: usize, r: usize) {
    if r < h {
        unsafe { *dirty.add(r) = 1 };
    }
}

// Part 2: what forbid needs, set once by solve, and what joins found. A
// static, so the join loop passes none of it: Cranelift keeps a loop's
// values in registers only while it has few and calls nothing.
struct Ctx {
    m: *mut u64,
    nw: usize,
    h: usize,
    dirty: *mut u8,
    s: usize,
    // Per tile joins found whose right side (2 * tile) or lower side (2 *
    // tile + 1) can't connect: the bits it had left then (at most 64).
    tile: [u32; 64],
    left: [u64; 64],
}
static mut CTX: Ctx =
    Ctx { m: core::ptr::null_mut(), nw: 0, h: 0, dirty: core::ptr::null_mut(), s: 0, tile: [0; 64], left: [0; 64] };

// Part 2: joins tile i0 + c to tile i0 + c + step for each bit c of `bits`
// (they are neighbours and now connect). Returns how many sides it put in
// CTX: those between the two ends of a new path, if they are neighbours
// (G::joins then checks that this isn't the last connection, closing the
// full loop, and marks them as not connecting).
//
// Pieces of trace are paths: oe holds, for a tile at one end of one, the
// tile at the other end (itself for a tile on its own; stale for one in
// the middle, which is never looked up again). Joining the two ends of one
// path closes a loop, which (on a board the reference accepts) is the one
// through every tile.
//
// SAFETY: oe has an entry per tile r * s + c.
#[inline(never)]
unsafe fn joins<E: End>(oe: *mut E, s: usize, i0: usize, step: usize, mut bits: u64) -> usize {
    unsafe {
        let tile = (&raw mut CTX.tile).cast::<u32>();
        let left = (&raw mut CTX.left).cast::<u64>();
        let mut n = 0;
        while bits != 0 {
            let i = i0.wrapping_add(bits.trailing_zeros() as usize);
            let j = i + step;
            bits &= bits - 1;
            let (a, b) = (E::ld(oe.add(i)), E::ld(oe.add(j)));
            E::st(oe.add(a), b);
            E::st(oe.add(b), a);
            // (If i and j were on their own, their ends are i and j, which
            // now connect; if a is j, the loop is closed.)
            let d = a.abs_diff(b);
            if ((a ^ i) | (b ^ j) != 0) & ((d == 1) | (d == s)) {
                *tile.add(n) = (2 * a.min(b) + (d != 1) as usize) as u32;
                *left.add(n) = bits;
                n += 1;
            }
        }
        n
    }
}

// Part 2: the side right of (or below) tile i can't connect.
//
// SAFETY: CTX is set.
#[cold]
#[inline(never)]
unsafe fn forbid(i: usize, right: bool) {
    unsafe {
        let (m, nw, h, dirty, s) = (CTX.m, CTX.nw, CTX.h, CTX.dirty, CTX.s);
        // i / s by a multiply, exact while i * s < 2^42 (i < h * s and
        // both are at most 2^20 + 1: the input is at most 1 MiB).
        let r = ((i as u64 * ((1u64 << 42) / s as u64 + 1)) >> 42) as usize;
        let c = i - r * s;
        let p = m.add((r + 1) * 4 * nw + if right { 0 } else { 2 * nw } + c / 64);
        let bit = 1u64 << (c % 64);
        if (*p | *p.add(nw)) & bit == 0 {
            *p.add(nw) |= bit;
            mark(dirty, h, r);
            if !right {
                mark(dirty, h, r + 1);
            }
        }
    }
}

struct G<E> {
    m: *mut u64,
    nw: usize,
    h: usize,
    // A flag per row that may have something new.
    dirty: *mut u8,
    // Part 2: path ends (see joins), for tiles r * s + c.
    oe: *mut E,
    s: usize,
    // Known connections; tiles that aren't obstructions, less one.
    edges: usize,
    last: usize,
}

impl<E: End> G<E> {
    #[inline(always)]
    unsafe fn blk(&self, r: usize) -> *mut u64 {
        // Row r's block; r = usize::MAX (row -1) is block 0.
        unsafe { self.m.add(r.wrapping_add(1) * 4 * self.nw) }
    }

    #[inline(always)]
    unsafe fn mark(&mut self, r: usize) {
        unsafe { mark(self.dirty, self.h, r) }
    }

    // Part 2: joins the tiles of row r across the sides in `bits` of word
    // k, to the right (or down).
    #[inline(always)]
    unsafe fn joins(&mut self, r: usize, k: usize, bits: u64, down: bool) {
        if bits != 0 {
            let i0 = r.wrapping_mul(self.s) + 64 * k;
            let step = if down { self.s } else { 1 };
            unsafe {
                let n = joins(self.oe, self.s, i0, step, bits);
                let all = bits.count_ones() as usize;
                for k in 0..n {
                    // Connections known after that join.
                    let e = self.edges + all - CTX.left[k].count_ones() as usize;
                    if e != self.last {
                        let t = CTX.tile[k] as usize;
                        forbid(t / 2, t & 1 == 0);
                    }
                }
                self.edges += all;
            }
        }
    }

    // Deduces what row r can until nothing changes in it (nw = NW words);
    // marks the rows next to it if a side between them became known.
    #[inline(always)]
    unsafe fn row<const NW: usize>(&mut self, r: usize) {
        unsafe {
            let me = self.blk(r);
            let up = self.blk(r.wrapping_sub(1));
            let ld = |p: *mut u64| -> [u64; NW] { core::array::from_fn(|k| *p.add(k)) };
            let (hy, hn) = (ld(me), ld(me.add(NW)));
            let (dy, dn) = (ld(me.add(2 * NW)), ld(me.add(3 * NW)));
            let (uy, un) = (ld(up.add(2 * NW)), ld(up.add(3 * NW)));
            // Per tile, from its up and down sides: both / either known to
            // connect, both / either known not to.
            let ya: [u64; NW] = core::array::from_fn(|k| uy[k] & dy[k]);
            let yo: [u64; NW] = core::array::from_fn(|k| uy[k] | dy[k]);
            let na: [u64; NW] = core::array::from_fn(|k| un[k] & dn[k]);
            let no: [u64; NW] = core::array::from_fn(|k| un[k] | dn[k]);
            let (mut a, mut b) = (hy, hn);
            let (mut y2, mut n2) = ([0; NW], [0; NW]);
            loop {
                // Tiles with two sides known to connect / known not to.
                for k in 0..NW {
                    let yl = a[k] << 1 | if k > 0 { a[k - 1] >> 63 } else { 0 };
                    let nl = b[k] << 1 | if k > 0 { b[k - 1] >> 63 } else { 1 };
                    y2[k] = ya[k] | a[k] & yl | yo[k] & (a[k] | yl);
                    n2[k] = na[k] | b[k] & nl | no[k] & (b[k] | nl);
                }
                // Their unknown sides left and right.
                let mut ch = 0;
                for k in 0..NW {
                    let ny = y2[k] | y2[k] >> 1 | if k + 1 < NW { y2[k + 1] << 63 } else { 0 };
                    let nn = n2[k] | n2[k] >> 1 | if k + 1 < NW { n2[k + 1] << 63 } else { 0 };
                    let (a2, b2) = (a[k] | nn & !b[k], b[k] | ny & !a[k]);
                    ch |= (a2 ^ a[k]) | (b2 ^ b[k]);
                    (a[k], b[k]) = (a2, b2);
                }
                if ch == 0 {
                    break;
                }
            }
            // And up and down.
            let (mut vu, mut vd) = (0, 0);
            for k in 0..NW {
                *me.add(k) = a[k];
                *me.add(NW + k) = b[k];
                let (uy2, un2) = (uy[k] | n2[k] & !un[k], un[k] | y2[k] & !uy[k]);
                let (dy2, dn2) = (dy[k] | n2[k] & !dn[k], dn[k] | y2[k] & !dy[k]);
                *up.add(2 * NW + k) = uy2;
                *up.add(3 * NW + k) = un2;
                *me.add(2 * NW + k) = dy2;
                *me.add(3 * NW + k) = dn2;
                vu |= (uy2 ^ uy[k]) | (un2 ^ un[k]);
                vd |= (dy2 ^ dy[k]) | (dn2 ^ dn[k]);
            }
            if LOOP {
                for k in 0..NW {
                    self.joins(r, k, a[k] ^ hy[k], false);
                    self.joins(r.wrapping_sub(1), k, *up.add(2 * NW + k) ^ uy[k], true);
                    self.joins(r, k, *me.add(2 * NW + k) ^ dy[k], true);
                }
            }
            if vu != 0 {
                self.mark(r.wrapping_sub(1));
            }
            if vd != 0 {
                self.mark(r + 1);
            }
        }
    }

    // row for any nw: one word at a time, with the same steps.
    #[inline(always)]
    unsafe fn row_any(&mut self, r: usize) {
        unsafe {
            let nw = self.nw;
            let me = self.blk(r);
            let up = self.blk(r.wrapping_sub(1));
            let (hy, hn, dy, dn) = (me, me.add(nw), me.add(2 * nw), me.add(3 * nw));
            let (uy, un) = (up.add(2 * nw), up.add(3 * nw));
            let two = |a: u64, b: u64, c: u64, d: u64| a & b | c & d | (a | b) & (c | d);
            loop {
                let mut ch = 0;
                let (mut cy, mut cn) = (0, 1);
                let (mut py, mut pn) = (0, 0);
                for k in 0..=nw {
                    let (y2, n2) = if k < nw {
                        let (a, b) = (*hy.add(k), *hn.add(k));
                        let (yl, nl) = (a << 1 | cy, b << 1 | cn);
                        (cy, cn) = (a >> 63, b >> 63);
                        (two(*uy.add(k), a, *dy.add(k), yl), two(*un.add(k), b, *dn.add(k), nl))
                    } else {
                        (0, 0)
                    };
                    if k > 0 {
                        let j = k - 1;
                        let (a, b) = (*hy.add(j), *hn.add(j));
                        let a2 = a | (pn | pn >> 1 | n2 << 63) & !b;
                        let b2 = b | (py | py >> 1 | y2 << 63) & !a;
                        *hy.add(j) = a2;
                        *hn.add(j) = b2;
                        ch |= (a2 ^ a) | (b2 ^ b);
                        if LOOP {
                            self.joins(r, j, a2 ^ a, false);
                        }
                        // Up and down, with this pass's counts (the last
                        // pass sees every change).
                        let (y, n) = (*uy.add(j), *un.add(j));
                        let (y2_, n2_) = (y | pn & !n, n | py & !y);
                        *uy.add(j) = y2_;
                        *un.add(j) = n2_;
                        if (y2_ ^ y) | (n2_ ^ n) != 0 {
                            self.mark(r.wrapping_sub(1));
                        }
                        if LOOP {
                            self.joins(r.wrapping_sub(1), j, y2_ ^ y, true);
                        }
                        let (y, n) = (*dy.add(j), *dn.add(j));
                        let (y2_, n2_) = (y | pn & !n, n | py & !y);
                        *dy.add(j) = y2_;
                        *dn.add(j) = n2_;
                        if (y2_ ^ y) | (n2_ ^ n) != 0 {
                            self.mark(r + 1);
                        }
                        if LOOP {
                            self.joins(r, j, y2_ ^ y, true);
                        }
                    }
                    (py, pn) = (y2, n2);
                }
                if ch == 0 {
                    break;
                }
            }
        }
    }

    // Sweeps down and up over the rows with something new until none has.
    #[inline(always)]
    unsafe fn run<const NW: usize>(&mut self) {
        unsafe {
            let h = self.h;
            let mut down = true;
            loop {
                let mut any = false;
                for t in 0..h {
                    let r = if down { t } else { h - 1 - t };
                    if *self.dirty.add(r) != 0 {
                        *self.dirty.add(r) = 0;
                        any = true;
                        if NW == 0 {
                            self.row_any(r);
                        } else {
                            self.row::<NW>(r);
                        }
                    }
                }
                if !any {
                    break;
                }
                down = !down;
            }
        }
    }
}

// One row's tiles as bitsets (bit c for column c) in t[..5 * nw] u64s:
// connects up, right, down, left, and is a '.'; bits w and up undefined.
// Returns false if a byte isn't a tile.
//
// SAFETY: p[..w.next_multiple_of(16)] readable, t[..5 * nw] writable,
// nw * 64 > w.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn masks(p: *const u8, w: usize, nw: usize, t: *mut u64) -> bool {
    use core::arch::wasm32::*;
    unsafe {
        let t = t.cast::<u16>();
        let mut bad = 0;
        let mut c = 0;
        while c < w {
            let v = v128_load(p.add(c).cast());
            let e = |b: u8| u8x16_eq(v, u8x16_splat(b));
            let (bar, dash, f, sev, l, j) = (e(b'|'), e(b'-'), e(b'F'), e(b'7'), e(b'L'), e(b'J'));
            let (hash, dot) = (e(b'#'), e(b'.'));
            let u = v128_or(bar, v128_or(l, j));
            let r = v128_or(dash, v128_or(f, l));
            let d = v128_or(bar, v128_or(f, sev));
            let lf = v128_or(dash, v128_or(sev, j));
            // u, r and d cover every trace.
            let any = v128_or(v128_or(u, r), v128_or(d, v128_or(hash, dot)));
            let i = c / 16;
            *t.add(i) = u8x16_bitmask(u);
            *t.add(4 * nw + i) = u8x16_bitmask(r);
            *t.add(8 * nw + i) = u8x16_bitmask(d);
            *t.add(12 * nw + i) = u8x16_bitmask(lf);
            *t.add(16 * nw + i) = u8x16_bitmask(dot);
            // Only the lanes before w count.
            let lanes = (1u32 << (w - c).min(16)) - 1;
            bad |= !(u8x16_bitmask(any) as u32) & lanes;
            c += 16;
        }
        bad == 0
    }
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn masks(p: *const u8, w: usize, nw: usize, t: *mut u64) -> bool {
    unsafe {
        for k in 0..5 * nw {
            *t.add(k) = 0;
        }
        for c in 0..w {
            let m: u64 = match *p.add(c) {
                b'.' => 16,
                b'#' => 0,
                b'|' => 1 | 4,
                b'-' => 2 | 8,
                b'F' => 4 | 2,
                b'7' => 4 | 8,
                b'L' => 1 | 2,
                b'J' => 1 | 8,
                _ => return false,
            };
            for a in 0..5 {
                *t.add(a * nw + c / 64) |= (m >> a & 1) << (c % 64);
            }
        }
        true
    }
}

// The board's width and height; None unless the lines can all be as long
// as the first.
//
// SAFETY: s[..len] readable.
unsafe fn dims(s: *const u8, len: usize) -> Option<(usize, usize)> {
    unsafe {
        if len == 0 {
            return Some((0, 0));
        }
        let mut w = 0;
        while w < len && *s.add(w) != b'\n' {
            w += 1;
        }
        let n = len + (*s.add(len - 1) != b'\n') as usize;
        if n % (w + 1) != 0 {
            return None;
        }
        Some((w, n / (w + 1)))
    }
}

// Whether part 2's path ends fit in u16s.
fn narrow(w: usize, h: usize) -> bool {
    h * (w + 1) <= 1 << 16
}

// The scratch memory solve needs, in bytes: one row's tiles (5 * nw u64s),
// rows -1..h of four bitsets of nw words, (part 2) path ends for every
// tile, a dirty flag per row.
//
// SAFETY: s[..len] readable.
unsafe fn need(s: *const u8, len: usize) -> usize {
    let (w, h) = unsafe { dims(s, len) }.unwrap_or((0, 0));
    let ends = if !LOOP { 0 } else if narrow(w, h) { 2 } else { 4 };
    // (iota16 writes up to 31 entries more.)
    8 * (w / 64 + 1) * (5 + 4 * (h + 1)) + ends * (h * (w + 1) + 32) + h
}

// The answer for the board in s[..len], or None if it isn't one (such as
// one with "\r\n" line ends, which the caller then removes).
//
// SAFETY: s[..len + 16] readable; mem 8-aligned, need(s, len) bytes,
// zeroed.
unsafe fn solve(s: *const u8, len: usize, mem: *mut u8) -> Option<u64> {
    unsafe {
        let (w, h) = dims(s, len)?;
        if h == 0 {
            return Some(0);
        }
        if !LOOP || narrow(w, h) { solve_as::<u16>(s, w, h, mem) } else { solve_as::<u32>(s, w, h, mem) }
    }
}

// solve, for a w x h board, with path ends as E.
//
// SAFETY: as for solve.
#[inline(always)]
unsafe fn solve_as<E: End>(s: *const u8, w: usize, h: usize, mem: *mut u8) -> Option<u64> {
    unsafe {
        let stride = w + 1;
        let nw = w / 64 + 1;
        let t = mem.cast::<u64>();
        let m = t.add(5 * nw);
        let oe = m.add(4 * nw * (h + 1)).cast::<E>();
        let dirty = oe.add(if LOOP { h * stride + 32 } else { 0 }).cast::<u8>();
        let mut g = G { m, nw, h, dirty, oe, s: stride, edges: 0, last: 0 };
        // Row -1: nothing below it connects (or it's a trace facing the edge).
        let b0 = g.blk(usize::MAX);
        for k in 0..nw {
            *b0.add(3 * nw + k) = ONES;
        }
        let mut walls = 0;
        // Bits w and up: obstructions.
        let pad = ONES << (w % 64);
        for r in 0..h {
            let row = s.add(r * stride);
            if !masks(row, w, nw, t) || (r + 1 < h && *row.add(w) != b'\n') {
                return None;
            }
            let p = g.blk(r);
            let q = g.blk(r.wrapping_sub(1));
            let get = |k: usize| {
                let last = if k + 1 == nw { pad } else { 0 };
                let x = |a: usize| *t.add(a * nw + k) & !last;
                // Connects up, right, down, left; known (not '.').
                (x(0), x(1), x(2), x(3), !x(4) | last)
            };
            let (mut cu, mut cr, mut cd, mut cl, mut kn) = get(0);
            for k in 0..nw {
                let (nu, nr, nd, nl, nk) = if k + 1 < nw { get(k + 1) } else { (0, 0, 0, 0, ONES) };
                // Bit c of H is the side between c and c + 1.
                *p.add(k) = cr | cl >> 1 | nl << 63;
                *p.add(nw + k) = kn & !cr | (kn & !cl) >> 1 | (nk & !nl) << 63;
                // Down sides, completed by the next row; up sides of the row
                // above.
                *p.add(2 * nw + k) = cd;
                *p.add(3 * nw + k) = kn & !cd;
                *q.add(2 * nw + k) |= cu;
                *q.add(3 * nw + k) |= kn & !cu;
                walls += (kn & !(cu | cr | cd | cl)).count_ones() as usize;
                (cu, cr, cd, cl, kn) = (nu, nr, nd, nl, nk);
            }
            walls -= 64 * nw - w;
        }
        // Last row: nothing below.
        let p = g.blk(h - 1);
        for k in 0..nw {
            *p.add(3 * nw + k) = ONES;
        }
        g.last = (w * h - walls).wrapping_sub(1);
        if LOOP {
            (CTX.m, CTX.nw, CTX.h, CTX.dirty, CTX.s) = (m, nw, h, dirty, stride);
            // Every tile on its own.
            E::iota(oe, h * stride);
            for r in 0..h {
                let p = g.blk(r);
                for k in 0..nw {
                    g.joins(r, k, *p.add(k), false);
                    if r + 1 < h {
                        g.joins(r, k, *p.add(2 * nw + k), true);
                    }
                }
            }
        }
        for r in 0..h {
            g.mark(r);
        }
        match nw {
            1 => g.run::<1>(),
            2 => g.run::<2>(),
            3 => g.run::<3>(),
            _ => g.run::<0>(),
        }
        // The sum, over tiles with two known connections: the base print
        // time (2, 3, 5, 7, 11, 13 for |, -, F, 7, L, J) by bit planes,
        // times 1 + r + 1000 c.
        let mut sum = 0u64;
        for r in 0..h {
            let p = g.blk(r);
            let q = g.blk(r.wrapping_sub(1));
            let (mut a, mut b) = (0u64, 0u64);
            let mut cy = 0;
            for k in 0..nw {
                let rr = *p.add(k);
                let l = rr << 1 | cy;
                cy = rr >> 63;
                let u = *q.add(2 * nw + k);
                let d = *p.add(2 * nw + k);
                let (ud, lr, dr, dl, ur, ul) = (u & d, l & rr, d & rr, d & l, u & rr, u & l);
                let planes = [lr | dr | dl | ur | ul, ud | lr | dl | ur, dr | dl | ul, ur | ul];
                for (i, &pl) in planes.iter().enumerate() {
                    let c = pl.count_ones() as u64;
                    a += c << i;
                    let mut pos = (64 * k) as u64 * c;
                    for (j, mask) in [
                        0xaaaa_aaaa_aaaa_aaaa_u64,
                        0xcccc_cccc_cccc_cccc,
                        0xf0f0_f0f0_f0f0_f0f0,
                        0xff00_ff00_ff00_ff00,
                        0xffff_0000_ffff_0000,
                        0xffff_ffff_0000_0000,
                    ]
                    .iter()
                    .enumerate()
                    {
                        pos += ((pl & mask).count_ones() as u64) << j;
                    }
                    b += pos << i;
                }
            }
            sum += (1 + r as u64) * a + 1000 * b;
        }
        Some(sum)
    }
}

// Removes each '\r' before a '\n' from s[..len]; returns the new length.
//
// SAFETY: s[..len] writable.
unsafe fn strip_cr(s: *mut u8, len: usize) -> usize {
    let mut o = 0;
    for i in 0..len {
        unsafe {
            let c = *s.add(i);
            if !(c == b'\r' && i + 1 < len && *s.add(i + 1) == b'\n') {
                *s.add(o) = c;
                o += 1;
            }
        }
    }
    o
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    let mut s = input.to_vec();
    s.extend([0; 16]);
    let run = |s: &[u8], len| {
        let mut mem = vec![0u64; unsafe { need(s.as_ptr(), len) }.div_ceil(8)];
        unsafe { solve(s.as_ptr(), len, mem.as_mut_ptr().cast()) }
    };
    let mut a = run(&s, input.len());
    if a.is_none() && input.contains(&b'\r') {
        let len = unsafe { strip_cr(s.as_mut_ptr(), input.len()) };
        a = run(&s, len);
    }
    aoc::answer(a.unwrap_or_else(|| bad()));
}
#[cfg(target_os = "wasi")]
mod wasi {
    use super::{need, solve, strip_cr};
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

    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
    }
    static mut ST: State = State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24] };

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
    #[inline]
    fn reach(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            unreachable();
        }
    }

    fn answer(mut n: u64) {
        // SAFETY: out is only used here, through raw pointers, i in 0..=20.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 20;
        unsafe {
            out.add(20).write(b'\n');
            loop {
                i -= 1;
                out.add(i).write(b'0' + (n % 10) as u8);
                n /= 10;
                if n == 0 {
                    break;
                }
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 21 - i;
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
    extern "C" fn _start() {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate.
        let base = (&raw const __heap_base).expose_provenance();
        let buf: *mut u8 = core::ptr::with_exposed_provenance_mut(base);
        let mut n = 0;
        loop {
            if n > CAP {
                unreachable();
            }
            reach(base + n + 1);
            let room = memory_size(0) * PAGE - (base + n);
            // SAFETY: buf[n..][..room] is inside memory, past the statics.
            let got = syscall(fd_read, 0, unsafe { buf.add(n) }, room.min(CAP + 1 - n));
            if got == 0 {
                break;
            }
            n += got;
        }
        // Scratch after the input and 16 bytes the row loads may read
        // (fresh memory: zero), 8-aligned.
        let mem = (base + n + 16 + 7) & !7;
        let p: *mut u8 = core::ptr::with_exposed_provenance_mut(mem);
        let mut need_ = unsafe { need(buf, n) };
        reach(mem + need_);
        // SAFETY: buf[..n + 16] readable, mem.. fresh memory past it.
        let mut a = unsafe { solve(buf, n, p) };
        if a.is_none() {
            // Maybe "\r\n" line ends: drop the '\r's and start over.
            let len = unsafe { strip_cr(buf, n) };
            if len != n {
                // SAFETY: as above; the first try wrote mem[..need_].
                unsafe {
                    core::ptr::write_bytes(p, 0, need_);
                    need_ = need(buf, len);
                    reach(mem + need_);
                    a = solve(buf, len, p);
                }
            }
        }
        answer(a.unwrap_or_else(|| super::bad()));
    }
}
