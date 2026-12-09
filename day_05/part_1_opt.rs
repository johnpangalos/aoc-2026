#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// The calculator walks a breadth-first search three presses deep, like the
// reference, with every distinct value summed as it is first seen. Most of
// the run is fixed cost (instantiate, three WASI calls), so the point is to
// touch one 4 KiB page, the one holding the I/O state, the input and every
// table, and to keep the presses free of unpredictable branches.
//
// Values run in u64 first. Anything that would leave u64 (a parse, an append
// or multiply past u64::MAX, an octal or replace result too long) abandons
// that run and the whole search runs again in u128, which matches the
// reference exactly: there an overflow traps, as the reference panics.

const APPEND: u32 = 0;
const MUL: u32 = 1;
const DIV: u32 = 2;
const REPLACE: u32 = 3;
const OCT: u32 = 4;
const BKSP: u32 = 5;
// A replace of one digit by one digit, the usual kind.
const REP1: u32 = 6;

// A button's numbers in the search's integer type. Append: x = A, y =
// 10^len(A), lim = the largest display it can append to (0 if 10^len(A)
// doesn't fit, or A starts with '+'). Multiply: x = A, lim = the largest display it can multiply.
// Divide: x = A. One-digit replace: x = A's digit, y = B's. Other replace: x
// and y are A's and B's places in the input (offset << 32 | length).
#[derive(Clone, Copy)]
struct Param<T> {
    kind: u32,
    x: T,
    y: T,
    lim: T,
}

// Values below this are deduplicated in a bitmap (1 KiB); the rest in a hash
// table that only exists once one shows up.
const SMALL: u32 = 1 << 13;

trait Num: Copy + Eq + Ord {
    const Z: Self;
    const MAX: Self;
    // MAX / 10 and MAX % 10, for overflow checks when parsing.
    const MAX10: Self;
    const MAXR: u8;
    const BITS: u32;
    // Bytes for a value's decimal digits.
    const DIG: usize;
    fn from_u8(d: u8) -> Self;
    fn from_u64(d: u64) -> Self;
    fn low64(self) -> u64;
    fn wmul(self, o: Self) -> Self;
    fn wadd(self, o: Self) -> Self;
    fn wsub(self, o: Self) -> Self;
    fn div(self, o: Self) -> Self;
    fn div10(self) -> Self;
    fn shr(self, s: u32) -> Self;
    fn lz(self) -> u32;
    fn small(self) -> Option<u32>;
    // min(self, SMALL).
    fn clamp_small(self) -> u32;
    fn hash(self) -> usize;
    fn wide(self) -> u128;
    // The value as a u64 for the SWAR paths: u64 only.
    fn swar(self) -> Option<u64>;
}

// x / 10 for x < 2^32 without a divide (wasm has no 64-bit high multiply,
// so LLVM leaves 64-bit divides by constants as divides).
#[inline(always)]
fn div10_32(x: u64) -> u64 {
    (x * 0xCCCC_CCCD) >> 35
}

impl Num for u64 {
    const Z: Self = 0;
    const MAX: Self = u64::MAX;
    const MAX10: Self = u64::MAX / 10;
    const MAXR: u8 = (u64::MAX % 10) as u8;
    const BITS: u32 = 64;
    const DIG: usize = 20;
    #[inline(always)]
    fn from_u8(d: u8) -> Self {
        d as u64
    }
    #[inline(always)]
    fn from_u64(d: u64) -> Self {
        d
    }
    #[inline(always)]
    fn low64(self) -> u64 {
        self
    }
    #[inline(always)]
    fn wmul(self, o: Self) -> Self {
        self.wrapping_mul(o)
    }
    #[inline(always)]
    fn wadd(self, o: Self) -> Self {
        self.wrapping_add(o)
    }
    #[inline(always)]
    fn wsub(self, o: Self) -> Self {
        self.wrapping_sub(o)
    }
    #[inline(always)]
    fn div(self, o: Self) -> Self {
        if (self | o) >> 32 == 0 { (self as u32 / o as u32) as u64 } else { self / o }
    }
    #[inline(always)]
    fn div10(self) -> Self {
        if self >> 32 == 0 { div10_32(self) } else { self / 10 }
    }
    #[inline(always)]
    fn shr(self, s: u32) -> Self {
        self >> s
    }
    #[inline(always)]
    fn lz(self) -> u32 {
        self.leading_zeros()
    }
    #[inline(always)]
    fn small(self) -> Option<u32> {
        if self < SMALL as u64 { Some(self as u32) } else { None }
    }
    #[inline(always)]
    fn clamp_small(self) -> u32 {
        self.min(SMALL as u64) as u32
    }
    #[inline(always)]
    fn hash(self) -> usize {
        (self.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize
    }
    #[inline(always)]
    fn wide(self) -> u128 {
        self as u128
    }
    #[inline(always)]
    fn swar(self) -> Option<u64> {
        Some(self)
    }
}

impl Num for u128 {
    const Z: Self = 0;
    const MAX: Self = u128::MAX;
    const MAX10: Self = u128::MAX / 10;
    const MAXR: u8 = (u128::MAX % 10) as u8;
    const BITS: u32 = 128;
    const DIG: usize = 40;
    #[inline(always)]
    fn from_u8(d: u8) -> Self {
        d as u128
    }
    #[inline(always)]
    fn from_u64(d: u64) -> Self {
        d as u128
    }
    #[inline(always)]
    fn low64(self) -> u64 {
        self as u64
    }
    #[inline(always)]
    fn wmul(self, o: Self) -> Self {
        self.wrapping_mul(o)
    }
    #[inline(always)]
    fn wadd(self, o: Self) -> Self {
        self.wrapping_add(o)
    }
    #[inline(always)]
    fn wsub(self, o: Self) -> Self {
        self.wrapping_sub(o)
    }
    #[inline(always)]
    fn div(self, o: Self) -> Self {
        if (self | o) >> 64 == 0 { (self as u64).div(o as u64) as u128 } else { self / o }
    }
    #[inline(always)]
    fn div10(self) -> Self {
        if self >> 64 == 0 { (self as u64).div10() as u128 } else { self / 10 }
    }
    #[inline(always)]
    fn shr(self, s: u32) -> Self {
        self >> s
    }
    #[inline(always)]
    fn lz(self) -> u32 {
        self.leading_zeros()
    }
    #[inline(always)]
    fn small(self) -> Option<u32> {
        if self < SMALL as u128 { Some(self as u32) } else { None }
    }
    #[inline(always)]
    fn clamp_small(self) -> u32 {
        self.min(SMALL as u128) as u32
    }
    #[inline(always)]
    fn hash(self) -> usize {
        ((self as u64 ^ (self >> 64) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize
    }
    #[inline(always)]
    fn wide(self) -> u128 {
        self
    }
    #[inline(always)]
    fn swar(self) -> Option<u64> {
        None
    }
}

// Eight decimal digits in a u64, one per byte, units in the low byte.
const ONES: u64 = 0x0101_0101_0101_0101;

// v < 10^8 as eight digit bytes.
#[inline(always)]
fn to_bcd(v: u64) -> u64 {
    // v / 10000 (exact below 3 * 10^10), then each half's / 100, then / 10,
    // two and then four lanes at a time; no lane's product reaches the next.
    let hi = (v * 0xD1B7_1759) >> 45;
    let x = (v - hi * 10000) | hi << 32;
    let q = ((x * 5243) >> 19) & 0x0000_007F_0000_007F;
    let y = (x - q * 100) | q << 16;
    let t = ((y * 103) >> 10) & 0x000F_000F_000F_000F;
    (y - t * 10) | t << 8
}

// Eight digit bytes (each at most 9) back to a number.
#[inline(always)]
fn from_bcd(z: u64) -> u64 {
    let p = (z & 0x00FF_00FF_00FF_00FF) + ((z >> 8) & 0x00FF_00FF_00FF_00FF) * 10;
    let q = (p & 0x0000_FFFF_0000_FFFF) + ((p >> 16) & 0x0000_FFFF_0000_FFFF) * 100;
    (q & 0xFFFF_FFFF) + (q >> 32) * 10000
}

// The octal digits of v < 8^8, one per byte, units in the low byte.
#[inline(always)]
fn octal_bytes(v: u64) -> u64 {
    let x = (v & 0xFFF) | (v >> 12) << 32;
    let x = (x & 0x0000_003F_0000_003F) | ((x >> 6) & 0x0000_003F_0000_003F) << 16;
    (x & 0x0007_0007_0007_0007) | ((x >> 3) & 0x0007_0007_0007_0007) << 8
}

// Parses a decimal number fed one byte at a time, as `str::parse` does for
// unsigned integers: an optional leading '+', then at least one digit and
// nothing else, and no overflow.
struct Acc<T> {
    w: T,
    started: bool,
    digits: bool,
    ok: bool,
}

impl<T: Num> Acc<T> {
    #[inline(always)]
    fn new() -> Self {
        Acc { w: T::Z, started: false, digits: false, ok: true }
    }
    #[inline(always)]
    fn digit(&mut self, d: u8) {
        if self.w > T::MAX10 || (self.w == T::MAX10 && d > T::MAXR) {
            self.ok = false;
        } else {
            self.w = self.w.wmul(T::from_u8(10)).wadd(T::from_u8(d));
        }
        self.digits = true;
    }
    #[inline(always)]
    fn byte(&mut self, c: u8) {
        let first = !self.started;
        self.started = true;
        if first && c == b'+' {
            return;
        }
        let d = c.wrapping_sub(b'0');
        if d > 9 {
            self.ok = false;
        } else {
            self.digit(d);
        }
    }
    #[inline(always)]
    fn bytes(&mut self, p: *const u8, n: usize) {
        for i in 0..n {
            // SAFETY: callers pass a range inside the input or scratch.
            self.byte(unsafe { *p.add(i) });
        }
    }
    #[inline(always)]
    fn finish(self) -> Option<T> {
        if self.ok && self.digits { Some(self.w) } else { None }
    }
}

#[inline(always)]
fn num<T: Num>(p: *const u8, n: usize) -> Option<T> {
    let mut acc = Acc::new();
    acc.bytes(p, n);
    acc.finish()
}

// The octal digits of v read as decimal, the long way.
#[inline(always)]
fn octal<T: Num>(v: T) -> Option<T> {
    let k = ((T::BITS - v.lz()).div_ceil(3)).max(1);
    let mut acc = Acc::new();
    for i in (0..k).rev() {
        acc.digit((v.shr(3 * i).low64() & 7) as u8);
    }
    acc.finish()
}

// s[..sn] (a display's digits) with every A replaced by B, as a number.
// Matches `str::replace`: leftmost non-overlapping matches, and an empty A
// matches at every boundary.
// SAFETY: the ranges are readable.
#[inline(always)]
unsafe fn replace<T: Num>(s: *const u8, sn: usize, a: *const u8, an: usize, b: *const u8, bn: usize) -> Option<T> {
    let mut acc = Acc::new();
    let mut i = 0;
    unsafe {
        if an == 0 {
            loop {
                acc.bytes(b, bn);
                if i == sn {
                    break;
                }
                acc.byte(*s.add(i));
                i += 1;
            }
        } else {
            while i < sn {
                if i + an <= sn && (0..an).all(|k| *s.add(i + k) == *a.add(k)) {
                    acc.bytes(b, bn);
                    i += an;
                } else {
                    acc.byte(*s.add(i));
                    i += 1;
                }
            }
        }
    }
    acc.finish()
}

// The button in inp[s..e] (a whitespace-free token), as the reference reads
// it: leading '[' and trailing ']' trimmed, then "oct", "bksp", "*A", "/A",
// "A->B" (at the first "->") or "A".
// SAFETY: inp[s..e + 4] is readable.
#[inline(always)]
unsafe fn button<T: Num>(inp: *const u8, mut s: usize, mut e: usize) -> Option<Param<T>> {
    let at = |i: usize| unsafe { *inp.add(i) };
    while s < e && at(s) == b'[' {
        s += 1;
    }
    while e > s && at(e - 1) == b']' {
        e -= 1;
    }
    let w = e - s;
    let mut p = Param { kind: APPEND, x: T::Z, y: T::Z, lim: T::Z };
    // The first four bytes (the input is followed by at least 64 readable).
    let head = unsafe { inp.add(s).cast::<u32>().read_unaligned() };
    if w == 3 && head & 0xFF_FFFF == u32::from_le_bytes(*b"oct\0") {
        p.kind = OCT;
    } else if w == 4 && head == u32::from_le_bytes(*b"bksp") {
        p.kind = BKSP;
    } else if w > 0 && (at(s) == b'*' || at(s) == b'/') {
        let a: T = num(unsafe { inp.add(s + 1) }, w - 1)?;
        p.x = a;
        if at(s) == b'*' {
            p.kind = MUL;
            p.lim = if a == T::Z { T::MAX } else { T::MAX.div(a) };
        } else {
            p.kind = DIV;
            if a == T::Z {
                return None;
            }
        }
    } else {
        let mut j = s;
        while j + 1 < e && !(at(j) == b'-' && at(j + 1) == b'>') {
            j += 1;
        }
        if j + 1 < e {
            let (al, b, bl) = (j - s, j + 2, e - j - 2);
            if al == 1 && bl == 1 && at(s).is_ascii_digit() && at(b).is_ascii_digit() {
                p.kind = REP1;
                p.x = T::from_u8(at(s) - b'0');
                p.y = T::from_u8(at(b) - b'0');
            } else {
                p.kind = REPLACE;
                p.x = T::from_u64((s as u64) << 32 | al as u64);
                p.y = T::from_u64((b as u64) << 32 | bl as u64);
            }
        } else {
            let a: T = num(unsafe { inp.add(s) }, w)?;
            let mut pow = T::from_u8(1);
            let mut fits = true;
            for _ in 0..w {
                if pow > T::MAX10 {
                    fits = false;
                    break;
                }
                pow = pow.wmul(T::from_u8(10));
            }
            p.x = a;
            p.y = pow;
            // A sign parses alone ("+5") but not after a value ("5+5"): then
            // lim stays 0, so the press fails on any value but 0.
            if fits && at(s) != b'+' {
                p.lim = T::MAX.wsub(a).div(pow);
            }
        }
    }
    Some(p)
}

// Bit k set if p[k] is whitespace, for 64 bytes. Whitespace is what
// `split_whitespace` splits on in ASCII: space and \t..\r.
#[cfg(not(target_os = "wasi"))]
fn ws_mask(p: *const u8) -> u64 {
    let mut m = 0;
    for k in 0..64 {
        let c = unsafe { *p.add(k) };
        m |= ((c == b' ' || c.wrapping_sub(9) < 5) as u64) << k;
    }
    m
}

// simd128 here, so the intrinsics inline into it; it inlines in turn into
// _start, which has simd128 too, once the parse is inlined there.
#[cfg(target_os = "wasi")]
#[inline]
#[target_feature(enable = "simd128")]
fn ws_mask(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let mut m = 0;
    for k in 0..4 {
        // SAFETY: the caller has 64 readable bytes at p.
        let c = unsafe { v128_load(p.add(16 * k).cast()) };
        let ws = v128_or(u8x16_eq(c, u8x16_splat(b' ')), u8x16_lt(u8x16_sub(c, u8x16_splat(9)), u8x16_splat(5)));
        m |= (u8x16_bitmask(ws) as u64) << (16 * k);
    }
    m
}

// The buttons, read in one pass: whitespace masks 64 bytes at a time, then
// a button per token. Writes them at `ps`; returns how many, or None if one
// doesn't parse (or doesn't fit T).
// SAFETY: inp[..len + 64] is readable; ps has room for (len + 1) / 2.
#[inline(always)]
unsafe fn buttons<T: Num>(inp: *const u8, len: usize, ps: *mut Param<T>) -> Option<usize> {
    let mut n = 0;
    let mut open = false;
    let mut tok = 0;
    let mut base = 0;
    while base < len {
        // Bytes past the end count as whitespace.
        let past = if len - base >= 64 { 0 } else { !0u64 << (len - base) };
        // SAFETY: 64 bytes are readable at inp + base; on wasm, _start
        // (simd128) is where this runs.
        #[allow(unused_unsafe)]
        let ws = unsafe { ws_mask(inp.add(base)) } | past;
        let mut rest = !0u64;
        loop {
            let t = if open { ws } else { !ws } & rest;
            if t == 0 {
                break;
            }
            let k = t.trailing_zeros();
            if open {
                unsafe { ps.add(n).write(button(inp, tok, base + k as usize)?) };
                n += 1;
            } else {
                tok = base + k as usize;
            }
            open = !open;
            rest = !0u64 << k;
        }
        base += 64;
    }
    if open {
        unsafe { ps.add(n).write(button(inp, tok, len)?) };
        n += 1;
    }
    Some(n)
}

// The hash table for values from SMALL up: slots (0 marks an empty one, as
// 0 always goes to the bitmap), a power of two of them, and how many are
// full. It lives here, not in the search's locals, so the press loops don't
// carry it (Cranelift spills what they carry).
struct Big {
    tab: usize,
    cap: usize,
    cnt: usize,
}
static mut BIG: Big = Big { tab: 0, cap: 0, cnt: 0 };

// Puts w (at least SMALL) in the table; 1 if it wasn't there.
#[inline(never)]
fn insert_big<T: Num>(w: T) -> usize {
    // SAFETY: BIG is only used here and reset by solve, single-threaded; its
    // table is arena memory of cap slots of T.
    unsafe {
        let big = &mut *&raw mut BIG;
        if big.cnt * 2 >= big.cap {
            // Move to a table twice the size (256 slots at first).
            let (old, cap) = (core::ptr::with_exposed_provenance::<T>(big.tab), big.cap);
            let ncap = if cap == 0 { 256 } else { cap * 2 };
            let tab = alloc(ncap * size_of::<T>()).cast::<T>();
            for i in 0..cap {
                let w = *old.add(i);
                if w != T::Z {
                    let mut h = w.hash() & (ncap - 1);
                    while *tab.add(h) != T::Z {
                        h = (h + 1) & (ncap - 1);
                    }
                    *tab.add(h) = w;
                }
            }
            big.tab = tab.expose_provenance();
            big.cap = ncap;
        }
        let tab = core::ptr::with_exposed_provenance_mut::<T>(big.tab);
        let mask = big.cap - 1;
        let mut h = w.hash() & mask;
        loop {
            let e = *tab.add(h);
            if e == w {
                return 0;
            }
            if e == T::Z {
                *tab.add(h) = w;
                big.cnt += 1;
                return 1;
            }
            h = (h + 1) & mask;
        }
    }
}

// The presses. Each kind of button has its own small function, which presses
// one button on the whole frontier cur[..cur_len] and writes the results
// that are new from `out` on, returning where they end, or null if a value
// leaves T (or the reference would panic).
//
// This is shaped for Cranelift, which runs the module on the board: in a big
// function it spills most of a loop's values, and in any loop it keeps only
// about five values in registers on x86 (the epoch check at the top of each
// loop may call out, and calls keep only the callee-saved registers). So the
// functions are small, each called from the three levels written out in
// `solve` (wasm-opt inlines a function with one caller), and the loops
// carry little: the bitmap is a static, at a fixed address, and the results
// go through one moving pointer.

// The bitmap of values seen below SMALL, then one word for the big ones.
static mut BITS: [u64; SMALL as usize / 64 + 1] = [0; SMALL as usize / 64 + 1];

// Writes w at out and moves out past it if w is new, or if it is big:
// `dedupe_big` sorts those out after the level. Branch-free, so the loops
// have one path through them (Cranelift also spills at joins): a big value
// sets bit 0 of the word past the bitmap, which tells the level to dedupe.
macro_rules! insert {
    ($out:expr, $w:expr) => {{
        let w: T = $w;
        let x = w.clamp_small();
        let word = (&raw mut BITS).cast::<u64>().add(x as usize >> 6);
        let old = *word;
        *word = old | 1 << (x & 63);
        *$out = w;
        $out = $out.add(((!(old >> (x & 63)) & 1) | (x == SMALL) as u64) as usize);
    }};
}

// Drops the big values in next[..k] that were seen before (in this level or
// an earlier one), in place; returns how many values are left.
#[cold]
#[inline(never)]
unsafe fn dedupe_big<T: Num>(next: *mut T, k: usize) -> usize {
    let mut out = 0;
    for j in 0..k {
        unsafe {
            let w = *next.add(j);
            let keep = if w.small().is_some() { 1 } else { insert_big(w) };
            *next.add(out) = w;
            out += keep;
        }
    }
    out
}

// SAFETY (all of them): p is a button of the right kind; cur[..cur_len] is
// the frontier; out has room for cur_len values.
#[inline(never)]
unsafe fn press_append<T: Num>(p: *const Param<T>, cur: *const T, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        let (a, pow, lim) = ((*p).x, (*p).y, (*p).lim);
        for j in 0..cur_len {
            let v = *cur.add(j);
            if v > lim && v != T::Z {
                return core::ptr::null_mut();
            }
            insert!(out, if v == T::Z { a } else { v.wmul(pow).wadd(a) });
        }
        out
    }
}

#[inline(never)]
unsafe fn press_mul<T: Num>(p: *const Param<T>, cur: *const T, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        let (a, lim) = ((*p).x, (*p).lim);
        for j in 0..cur_len {
            let v = *cur.add(j);
            if v > lim {
                return core::ptr::null_mut();
            }
            insert!(out, v.wmul(a));
        }
        out
    }
}

#[inline(never)]
unsafe fn press_div<T: Num>(p: *const Param<T>, cur: *const T, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        let a = (*p).x;
        for j in 0..cur_len {
            insert!(out, (*cur.add(j)).div(a));
        }
        out
    }
}

#[inline(never)]
unsafe fn press_bksp<T: Num>(cur: *const T, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        for j in 0..cur_len {
            insert!(out, (*cur.add(j)).div10());
        }
        out
    }
}

#[inline(never)]
unsafe fn press_oct<T: Num>(cur: *const T, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        for j in 0..cur_len {
            let v = *cur.add(j);
            let w = match v.swar() {
                Some(v) if v < 1 << 24 => T::from_u64(from_bcd(octal_bytes(v))),
                _ => match octal(v) {
                    Some(w) => w,
                    None => return core::ptr::null_mut(),
                },
            };
            insert!(out, w);
        }
        out
    }
}

// A one-digit replace on the frontier as digit bytes (see `bcd_frontier`).
#[inline(never)]
unsafe fn press_rep1<T: Num>(p: *const Param<T>, bcd: *const u64, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        let (a, b) = ((*p).x.low64(), (*p).y.low64());
        let (a8, ab) = (a * ONES, a ^ b);
        for j in 0..cur_len {
            let (z, digits) = (*bcd.add(2 * j), *bcd.add(2 * j + 1));
            // Bytes equal to a: z ^ a*ONES has a zero byte there, and no
            // byte above 0x0F, so adding 0x7F sets a byte's top bit unless
            // it was zero.
            let m = !(z ^ a8).wrapping_add(0x7F * ONES) & 0x80 * ONES & digits;
            insert!(out, T::from_u64(from_bcd(z ^ (m >> 7) * ab)));
        }
        out
    }
}

// Any replace on the frontier as decimal strings (see `dig_frontier`).
#[inline(never)]
unsafe fn press_replace<T: Num>(inp: *const u8, p: *const Param<T>, dig: *const u8, cur_len: usize, mut out: *mut T) -> *mut T {
    unsafe {
        let lens = dig.add(cur_len * T::DIG);
        let (x, y) = ((*p).x.low64(), (*p).y.low64());
        let one = [b'0' + x as u8, b'0' + y as u8];
        let ((a, an), (b, bn)) = if (*p).kind == REP1 {
            ((one.as_ptr(), 1), (one.as_ptr().add(1), 1))
        } else {
            ((inp.add((x >> 32) as usize), x as u32 as usize), (inp.add((y >> 32) as usize), y as u32 as usize))
        };
        for j in 0..cur_len {
            let sn = *lens.add(j) as usize;
            match replace::<T>(dig.add((j + 1) * T::DIG - sn), sn, a, an, b, bn) {
                Some(w) => insert!(out, w),
                None => return core::ptr::null_mut(),
            }
        }
        out
    }
}

// The frontier as digit bytes for one-digit replaces, if it is all below
// 10^8 (else null): value j's bytes, and a mask of the bytes that are its
// digits.
#[inline(never)]
unsafe fn bcd_frontier<T: Num>(cur: *const T, cur_len: usize) -> *mut u64 {
    unsafe {
        let mut top = 0;
        for j in 0..cur_len {
            top = top.max((*cur.add(j)).swar().unwrap_or(u64::MAX));
        }
        if top >= 100_000_000 {
            return core::ptr::null_mut();
        }
        let bcd = alloc(cur_len * 16).cast::<u64>();
        for j in 0..cur_len {
            let z = to_bcd((*cur.add(j)).low64());
            let hb = (63 - (z | 1).leading_zeros()) & !7;
            *bcd.add(2 * j) = z;
            *bcd.add(2 * j + 1) = u64::MAX >> (56 - hb);
        }
        bcd
    }
}

// The frontier as decimal strings, for other replaces: value j's digits are
// the last lens[j] bytes of its T::DIG-byte slot, and lens follows the
// slots.
#[inline(never)]
unsafe fn dig_frontier<T: Num>(cur: *const T, cur_len: usize) -> *mut u8 {
    unsafe {
        let dig = alloc(cur_len * (T::DIG + 1));
        let lens = dig.add(cur_len * T::DIG);
        for j in 0..cur_len {
            let mut x = *cur.add(j);
            let end = dig.add((j + 1) * T::DIG);
            let mut i = 0;
            loop {
                let q = x.div10();
                i += 1;
                *end.sub(i) = b'0' + x.low64().wrapping_sub(q.low64().wrapping_mul(10)) as u8;
                x = q;
                if x == T::Z {
                    break;
                }
            }
            *lens.add(j) = i as u8;
        }
        dig
    }
}

// The sum of every value reachable in at most three presses, or None if a
// value leaves T (or the reference would panic). The frontier never holds 0
// after the first level (0 is seen from the start), so the frontiers hold
// every other value seen, once.
// SAFETY: inp[..len + 64] is readable; BITS is all zero.
#[inline(always)]
unsafe fn solve<T: Num>(inp: *const u8, len: usize) -> Option<u128> {
    unsafe {
        let ps = reserve((len + 1) / 2 * size_of::<Param<T>>()).cast::<Param<T>>();
        let n = buttons(inp, len, ps)?;
        alloc(n * size_of::<Param<T>>());
        let (mut has_rep1, mut has_rep) = (false, false);
        for i in 0..n {
            has_rep1 |= (*ps.add(i)).kind == REP1;
            has_rep |= (*ps.add(i)).kind == REPLACE;
        }

        let bits = (&raw mut BITS).cast::<u64>();
        let flag = bits.add(SMALL as usize / 64);
        *bits = 1;
        BIG = Big { tab: 0, cap: 0, cnt: 0 };
        let mut sum: u128 = 0;
        let zero = alloc(size_of::<T>()).cast::<T>();
        // One level: every button pressed on the frontier, the new values
        // summed. Written out three times, not as a loop (see above).
        macro_rules! step {
            ($cur:expr, $cur_len:expr) => {{
                let (cur, cur_len) = ($cur, $cur_len);
                let next = alloc(n.checked_mul(cur_len)?.checked_mul(size_of::<T>())?).cast::<T>();
                let bcd = if has_rep1 { bcd_frontier(cur, cur_len) } else { core::ptr::null_mut() };
                let dig = if has_rep || (has_rep1 && bcd.is_null()) { dig_frontier(cur, cur_len) } else { core::ptr::null_mut() };
                let mut out = next;
                for i in 0..n {
                    let p = ps.add(i);
                    out = match (*p).kind {
                        APPEND => press_append(p, cur, cur_len, out),
                        MUL => press_mul(p, cur, cur_len, out),
                        DIV => press_div(p, cur, cur_len, out),
                        OCT => press_oct(cur, cur_len, out),
                        BKSP => press_bksp(cur, cur_len, out),
                        REP1 if !bcd.is_null() => press_rep1(p, bcd, cur_len, out),
                        _ => press_replace(inp, p, dig, cur_len, out),
                    };
                    if out.is_null() {
                        return None;
                    }
                }
                let mut k = out.offset_from(next) as usize;
                if *flag != 0 {
                    *flag = 0;
                    k = dedupe_big(next, k);
                }
                for j in 0..k {
                    sum = sum.wrapping_add((*next.add(j)).wide());
                }
                (next, k)
            }};
        }
        let (l1, k1) = step!(zero, 1);
        let (l2, k2) = step!(l1, k1);
        step!(l2, k2);
        Some(sum)
    }
}

// The u128 search, for inputs whose values leave u64.
#[cold]
#[inline(never)]
unsafe fn solve_wide(inp: *const u8, len: usize) -> u128 {
    unsafe {
        // The u64 search left the bitmap in use.
        (&raw mut BITS).write_bytes(0, 1);
        match solve::<u128>(inp, len) {
            Some(s) => s,
            None => fail(),
        }
    }
}

// The u64 search: true with the answer in SUM, or false if it needs u128.
// Its own function, not inlined into _start, where Cranelift would spill
// most of its loops' values (see `run`).
#[inline(never)]
#[unsafe(no_mangle)]
unsafe extern "C" fn solve_narrow(inp: *const u8, len: usize) -> bool {
    unsafe {
        match solve::<u64>(inp, len) {
            Some(s) => {
                SUM = s;
                true
            }
            None => false,
        }
    }
}
static mut SUM: u128 = 0;

// SAFETY: inp[..len] is the input, and the arena starts past it.
#[inline(always)]
unsafe fn run(inp: *const u8, len: usize) -> u128 {
    unsafe {
        // The token scan reads up to 63 bytes past the input.
        reserve(64);
        if solve_narrow(inp, len) { SUM } else { solve_wide(inp, len) }
    }
}

// The arena: zeroed memory past the input, handed out 16-byte aligned and
// never freed. reserve() makes room without taking it; alloc() takes it.
static mut BUMP: usize = 0;

fn reserve(bytes: usize) -> *mut u8 {
    // SAFETY: BUMP is only used here and in alloc/main, single-threaded.
    unsafe {
        let p = (BUMP + 15) & !15;
        let Some(end) = p.checked_add(bytes) else { fail() };
        ensure(end);
        core::ptr::with_exposed_provenance_mut(p)
    }
}

fn alloc(bytes: usize) -> *mut u8 {
    let p = reserve(bytes);
    // SAFETY: as in reserve.
    unsafe { BUMP = p as usize + bytes };
    p
}

// Natively the arena is one big zeroed block, with the input copied to its
// start.
#[cfg(not(target_os = "wasi"))]
static mut END: usize = 0;

#[cfg(not(target_os = "wasi"))]
fn ensure(end: usize) {
    if end > unsafe { END } {
        panic!("arena full");
    }
}

#[cfg(not(target_os = "wasi"))]
fn fail() -> ! {
    std::process::exit(101)
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    use std::io::Read;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let arena: &mut [u128] = Box::leak(vec![0u128; (input.len() + (64 << 20)) / 16].into_boxed_slice());
    let base = arena.as_mut_ptr().cast::<u8>();
    unsafe {
        base.copy_from_nonoverlapping(input.as_ptr(), input.len());
        BUMP = base.expose_provenance() + input.len();
        END = base.expose_provenance() + arena.len() * 16;
        println!("{}", run(base, input.len()));
    }
}

#[cfg(target_os = "wasi")]
use wasi::{ensure, fail};

#[cfg(target_os = "wasi")]
mod wasi {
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
        // Set by wasm-ld: the end of the statics (and of the stack below them).
        static __heap_base: u8;
    }

    const PAGE: usize = 65536;
    // The leaderboard caps input at 1 MiB; one spare byte detects more.
    const CAP: usize = 1 << 20;

    // All mutable state but BUMP. The stack (unused) sits below the statics,
    // so they start the first 4 KiB page past it, and the input and the
    // arena follow them in the same page while they fit.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u128::MAX has 39, plus the newline.
        out: [u8; 40],
    }
    static mut ST: State = State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 40] };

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

    // Grows memory to hold `end`. Memory past the input was never written,
    // so it is zero.
    #[inline(always)]
    pub fn ensure(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            unreachable();
        }
    }

    pub fn fail() -> ! {
        unreachable()
    }

    fn answer(mut n: u128) {
        use super::Num;
        // SAFETY: out is only used here, through raw pointers, i in 0..=39.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 39;
        unsafe {
            out.add(39).write(b'\n');
            loop {
                let q = n.div10();
                i -= 1;
                out.add(i).write(b'0' + (n as u32).wrapping_sub((q as u32).wrapping_mul(10)) as u8);
                n = q;
                if n == 0 {
                    break;
                }
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 40 - i;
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

    // simd128 is on here so the whitespace masks inline.
    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        // The input goes right after the statics, growing memory as it fills.
        let start: usize = (&raw const __heap_base).expose_provenance();
        let mut len = 0;
        loop {
            if len > CAP {
                unreachable();
            }
            let mut room = memory_size(0) * PAGE - (start + len);
            if room == 0 {
                if memory_grow(0, len / PAGE + 1) == usize::MAX {
                    unreachable();
                }
                room = memory_size(0) * PAGE - (start + len);
            }
            let n = syscall(fd_read, 0, core::ptr::with_exposed_provenance(start + len), room.min(CAP + 1 - len));
            if n == 0 {
                break;
            }
            len += n;
        }
        // SAFETY: the arena starts past the input, start[..len], which is
        // written above and never again.
        unsafe { super::BUMP = start + len };
        answer(unsafe { super::run(core::ptr::with_exposed_provenance(start), len) });
    }
}
