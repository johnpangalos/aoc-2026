#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Every value the screen can show is in 0..=9999, so the search is a flood
// fill over 10,000 states, kept as bit sets in a decimal layout: chunk c
// (a u16) holds values 10c..10c+9, bit j for value 10c + j. A press that
// would show more than four digits does nothing, so it is never made.
//
// The fill works a row at a time: row r is chunks 10r..10r+9 (values
// 100r..100r+99), loaded as two overlapping vectors of 8 chunks. Each round
// lists the rows with values not yet pressed (`nw`: hits & !seen), then
// takes them a few at a time and presses every button on their new values,
// OR-ing the results into `hits`, so values found during a round join the
// rows still to come; it stops when a round finds nothing new. The decimal
// layout makes most buttons work on whole chunks instead of single values:
// - backspace: value c is reached iff chunk c has a new bit, so a row's 10
//   chunks give 10 consecutive target bits;
// - a one-digit replace A -> B moves bit A to bit B inside every chunk and
//   moves chunk c to c with its own digits A replaced;
// - divide by A <= 9: target chunk q comes from chunks qA..qA+A-1, whose
//   10A bits fold A at a time into 10 (a shift-and-compact in one word);
// - multiply by A <= 9 is the reverse: chunk c spreads into chunks
//   cA..cA+A-1;
// - append one digit y: value c goes to bit y of chunk c;
// - oct: values 8m..8m+7 are bits 0..7 of chunk oct(m), so every 40 values
//   (4 chunks) become 5 byte-sized ORs.
// Other appends, multiplies, divides and replaces go a bit at a time.
// Everything (bit sets, I/O state, the input and the buttons) fits in two
// 4 KiB pages.

// Kinds. AFF: v * x + y for v <= lim (append, multiply); MULS: v * x for
// x <= 9; APP1: append the digit y. BKSP: v / 10. DIVS: v / x for x <= 9.
// DIVG: v / x for other x, with v / x = v * y >> z. OCT: v <= 4095.
// REP1: a one-digit replace of x by y. REPL: any other replace, A at
// inp[x..x + y], B at inp[z..z + w].
const AFF: u32 = 0;
const BKSP: u32 = 1;
const DIVS: u32 = 2;
const DIVG: u32 = 3;
const OCT: u32 = 4;
const REP1: u32 = 5;
const REPL: u32 = 6;
const MULS: u32 = 7;
const APP1: u32 = 8;

#[derive(Clone, Copy)]
#[repr(C)]
struct Btn {
    kind: u32,
    lim: u32,
    x: u32,
    y: u32,
    z: u32,
    w: u32,
}

// 1000 chunks hold 0..=9999, plus spares (always zero) that the divide and
// oct read past the end.
const NCH: usize = 1016;

#[repr(C)]
struct Mem {
    // Values some press has reached.
    hits: [u16; NCH],
    // Values whose presses are done (or under way).
    seen: [u16; NCH],
    // The new values of the rows being pressed: hits & !seen.
    nw: [u16; NCH],
    // The rows with new values this round, ascending.
    list: [u8; 128],
    // Scratch: a press's table (per digit j: chunk offset, bits), and
    // lanes spilled for a scalar loop.
    tab: [u16; 32],
    // wasm I/O state (unused natively).
    iov: [usize; 2],
    nio: usize,
    out: [u8; 12],
}

static mut M: Mem =
    Mem { hits: [0; NCH], seen: [0; NCH], nw: [0; NCH], list: [0; 128], tab: [0; 32], iov: [0; 2], nio: 0, out: [0; 12] };

// Eight u16 lanes: a v128 on wasm, an array natively (same results).
#[cfg(target_os = "wasi")]
mod v {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct V(pub v128);

    macro_rules! op {
        ($name:ident, $f:ident) => {
            #[inline]
            #[target_feature(enable = "simd128")]
            pub fn $name(self, o: V) -> V {
                V($f(self.0, o.0))
            }
        };
    }

    impl V {
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn splat(x: u32) -> V {
            V(u16x8_splat(x as u16))
        }
        // Lane i: 1 << (s + i), for s = 0 or 2.
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn pow2(s: u32) -> V {
            if s == 0 { V(u16x8(1, 2, 4, 8, 16, 32, 64, 128)) } else { V(u16x8(4, 8, 16, 32, 64, 128, 256, 512)) }
        }
        // SAFETY: p[..8] is readable.
        #[inline]
        #[target_feature(enable = "simd128")]
        pub unsafe fn load(p: *const u16) -> V {
            V(unsafe { v128_load(p.cast()) })
        }
        // SAFETY: p[..8] is writable.
        #[inline]
        #[target_feature(enable = "simd128")]
        pub unsafe fn store(self, p: *mut u16) {
            unsafe { v128_store(p.cast(), self.0) }
        }
        op!(and, v128_and);
        op!(or, v128_or);
        op!(andnot, v128_andnot);
        op!(ne, i16x8_ne);
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn shr(self, s: u32) -> V {
            V(u16x8_shr(self.0, s))
        }
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn shl(self, s: u32) -> V {
            V(i16x8_shl(self.0, s))
        }
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn any(self) -> bool {
            v128_any_true(self.0)
        }
        // Bit i set if lane i is nonzero.
        #[inline]
        #[target_feature(enable = "simd128")]
        pub fn nonzero_mask(self) -> u32 {
            !(i16x8_bitmask(i16x8_eq(self.0, u16x8_splat(0))) as u32) & 0xFF
        }
    }

    // Bit k set if p[k] is whitespace (space, \t..\r), for 64 bytes.
    // SAFETY: p[..64] is readable.
    #[inline]
    #[target_feature(enable = "simd128")]
    pub unsafe fn ws_mask(p: *const u8) -> u64 {
        let mut m = 0;
        for k in 0..4 {
            let c = unsafe { v128_load(p.add(16 * k).cast()) };
            let ws = v128_or(u8x16_eq(c, u8x16_splat(b' ')), u8x16_lt(u8x16_sub(c, u8x16_splat(9)), u8x16_splat(5)));
            m |= (u8x16_bitmask(ws) as u64) << (16 * k);
        }
        m
    }
}

#[cfg(not(target_os = "wasi"))]
mod v {
    #[derive(Clone, Copy)]
    pub struct V(pub [u16; 8]);

    macro_rules! op {
        ($name:ident, |$a:ident, $b:ident| $e:expr) => {
            pub fn $name(self, o: V) -> V {
                V(core::array::from_fn(|i| {
                    let ($a, $b) = (self.0[i], o.0[i]);
                    $e
                }))
            }
        };
    }

    impl V {
        pub fn splat(x: u32) -> V {
            V([x as u16; 8])
        }
        pub fn pow2(s: u32) -> V {
            V(core::array::from_fn(|i| 1 << (s as usize + i)))
        }
        pub unsafe fn load(p: *const u16) -> V {
            V(core::array::from_fn(|i| unsafe { *p.add(i) }))
        }
        pub unsafe fn store(self, p: *mut u16) {
            for i in 0..8 {
                unsafe { *p.add(i) = self.0[i] };
            }
        }
        op!(and, |a, b| a & b);
        op!(or, |a, b| a | b);
        op!(andnot, |a, b| a & !b);
        op!(ne, |a, b| if a != b { !0 } else { 0 });
        pub fn shr(self, s: u32) -> V {
            V(self.0.map(|a| a >> s))
        }
        pub fn shl(self, s: u32) -> V {
            V(self.0.map(|a| a << s))
        }
        pub fn any(self) -> bool {
            self.0.iter().any(|&a| a != 0)
        }
        pub fn nonzero_mask(self) -> u32 {
            (0..8).map(|i| ((self.0[i] != 0) as u32) << i).sum()
        }
    }

    pub unsafe fn ws_mask(p: *const u8) -> u64 {
        let mut m = 0;
        for k in 0..64 {
            let c = unsafe { *p.add(k) };
            m |= ((c == b' ' || c.wrapping_sub(9) < 5) as u64) << k;
        }
        m
    }
}

use v::{V, ws_mask};

// A number as `str::parse` reads it (an optional '+', then at least one
// digit and nothing else), clamped to 10000; None if it doesn't parse.
// Past u128 the reference panics, which this doesn't check: any answer will
// do for an input the reference rejects (and u128 arithmetic would put
// __multi3's results on the shadow stack, a page of its own).
// SAFETY: p[..n] is readable.
unsafe fn num(p: *const u8, n: usize) -> Option<u32> {
    let mut i = (n > 0 && unsafe { *p } == b'+') as usize;
    if i == n {
        return None;
    }
    let mut v = 0u32;
    while i < n {
        let d = unsafe { *p.add(i) }.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        v = (v * 10 + d as u32).min(10000);
        i += 1;
    }
    Some(v)
}

// floor(v / a) = v * m >> s for every v < 2^14 (Granlund-Montgomery with
// N = 14: s = 14 + ceil(log2 a), m = ceil(2^s / a) <= 2^15, so v * m <
// 2^29), for 2 <= a <= 9999.
fn div_magic(a: u32) -> (u32, u32) {
    let s = 14 + (32 - (a - 1).leading_zeros());
    (((1u64 << s) + a as u64 - 1) as u32 / a, s)
}

// What `button` found.
const SKIP: u32 = 0;
const KEEP: u32 = 1;
const PANIC: u32 = 2;

// The button in inp[s..e] (a whitespace-free token), as the reference reads
// it: leading '[' and trailing ']' trimmed, then "oct", "bksp", "*A", "/A",
// "A->B" (at the first "->") or "A", written to `out` (KEEP). SKIP for a
// button that can never lead anywhere new; PANIC if the reference panics on
// it (it doesn't parse, or divides by 0, which it does at the first press,
// on 0). Results go through `out`, not the return value, so nothing lands
// on the shadow stack (a page of its own).
// SAFETY: inp[s..e] is readable, out writable.
unsafe fn button(inp: *const u8, mut s: usize, mut e: usize, out: *mut Btn) -> u32 {
    let at = |i: usize| unsafe { *inp.add(i) };
    while s < e && at(s) == b'[' {
        s += 1;
    }
    while e > s && at(e - 1) == b']' {
        e -= 1;
    }
    let n = e - s;
    // SAFETY: out is writable.
    let b = unsafe { &mut *out };
    *b = Btn { kind: OCT, lim: 4095, x: 0, y: 0, z: 0, w: 0 };
    if n == 3 && at(s) == b'o' && at(s + 1) == b'c' && at(s + 2) == b't' {
        return KEEP;
    }
    if n == 4 && at(s) == b'b' && at(s + 1) == b'k' && at(s + 2) == b's' && at(s + 3) == b'p' {
        b.kind = BKSP;
        return KEEP;
    }
    if n > 0 && (at(s) == b'*' || at(s) == b'/') {
        let Some(a) = (unsafe { num(inp.add(s + 1), n - 1) }) else { return PANIC };
        if at(s) == b'/' && a == 0 {
            return PANIC;
        }
        // *0, *1 and /1 lead only to values already seen, and so does
        // anything past 9999 (only 0 can be multiplied by it, and dividing
        // by it gives 0).
        if a < 2 || a > 9999 {
            return SKIP;
        }
        if at(s) == b'*' {
            b.kind = if a <= 9 { MULS } else { AFF };
            b.lim = 9999 / a;
            b.x = a;
        } else if a == 10 {
            b.kind = BKSP;
        } else {
            b.kind = if a <= 9 { DIVS } else { DIVG };
            b.x = a;
            (b.y, b.z) = div_magic(a);
        }
        return KEEP;
    }
    let mut j = s;
    while j + 1 < e && !(at(j) == b'-' && at(j + 1) == b'>') {
        j += 1;
    }
    if j + 1 < e {
        let (an, c, cn) = (j - s, j + 2, e - j - 2);
        // An A that isn't all digits, or is longer than the screen, never
        // matches; A -> A changes nothing.
        if an > 4 || (0..an).any(|k| !at(s + k).is_ascii_digit()) {
            return SKIP;
        }
        if an == cn && (0..an).all(|k| at(s + k) == at(c + k)) {
            return SKIP;
        }
        if an == 1 && cn == 1 && at(c).is_ascii_digit() {
            b.kind = REP1;
            b.x = (at(s) - b'0') as u32;
            b.y = (at(c) - b'0') as u32;
        } else {
            b.kind = REPL;
            (b.x, b.y, b.z, b.w) = (s as u32, an as u32, c as u32, cn as u32);
        }
        return KEEP;
    }
    let Some(a) = (unsafe { num(inp.add(s), n) }) else { return PANIC };
    if a > 9999 {
        return SKIP;
    }
    b.kind = AFF;
    b.y = a;
    // "v+A" is no number (the reference panics on any v but 0), and v
    // followed by 5 or more digits is past 9999 for any v but 0.
    b.lim = 0;
    if at(s) != b'+' && n <= 4 {
        b.x = 10;
        for _ in 1..n {
            b.x *= 10;
        }
        b.lim = (9999 - a) / b.x;
        if n == 1 {
            b.kind = APP1;
        }
    }
    KEEP
}

// The buttons, read in one pass: whitespace masks 64 bytes at a time, then
// a button per token. Writes the ones that can lead somewhere at `bs`;
// returns how many, or None if one doesn't parse.
// SAFETY: inp[..len + 64] is readable; bs has room for (len + 1) / 2.
#[cfg_attr(target_os = "wasi", target_feature(enable = "simd128"))]
unsafe fn buttons(inp: *const u8, len: usize, bs: *mut Btn) -> Option<usize> {
    let mut n = 0;
    let mut open = false;
    let mut tok = 0;
    let mut base = 0;
    loop {
        let (ws, end) = if base < len {
            // Bytes past the end count as whitespace.
            let past = if len - base >= 64 { 0 } else { !0u64 << (len - base) };
            (unsafe { ws_mask(inp.add(base)) } | past, false)
        } else {
            (!0, true)
        };
        let mut rest = !0u64;
        loop {
            let t = if open { ws } else { !ws } & rest;
            if t == 0 {
                break;
            }
            let k = t.trailing_zeros();
            if open {
                match unsafe { button(inp, tok, base + k as usize, bs.add(n)) } {
                    KEEP => n += 1,
                    SKIP => {}
                    _ => return None,
                }
            } else {
                tok = base + k as usize;
            }
            open = !open;
            rest = !0u64 << k;
        }
        if end {
            return Some(n);
        }
        base += 64;
    }
}

// The general replace on v: the value shown after it (0 if it does nothing),
// or None where the reference panics (the result is no number).
// Out of line: it keeps v's digits on the shadow stack.
// SAFETY: inp[a..a + an] and inp[c..c + cn] are readable.
#[inline(never)]
unsafe fn replace(v: u32, inp: *const u8, a: usize, an: usize, c: usize, cn: usize) -> Option<u32> {
    // v's decimal digits.
    let mut s = [0u8; 4];
    let mut sn = 0;
    let mut t = v;
    loop {
        s[sn] = b'0' + (t % 10) as u8;
        sn += 1;
        t /= 10;
        if t == 0 {
            break;
        }
    }
    s[..sn].reverse();
    // The result, a byte at a time: (bytes, digits, significant digits,
    // value of the first four significant ones).
    let mut st = (0usize, 0usize, 0usize, 0u32);
    let mut feed = |x: u8| -> Option<()> {
        let first = st.0 == 0;
        st.0 += 1;
        if first && x == b'+' {
            return Some(());
        }
        let d = x.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        st.1 += 1;
        if st.2 > 0 || d != 0 {
            st.2 += 1;
            if st.2 <= 4 {
                st.3 = st.3 * 10 + d as u32;
            }
        }
        Some(())
    };
    let feed_c = |feed: &mut dyn FnMut(u8) -> Option<()>| -> Option<()> {
        for k in 0..cn {
            feed(unsafe { *inp.add(c + k) })?;
        }
        Some(())
    };
    if an == 0 {
        // An empty pattern matches before every character and at the end.
        feed_c(&mut feed)?;
        for &x in &s[..sn] {
            feed(x)?;
            feed_c(&mut feed)?;
        }
    } else {
        let mut i = 0;
        while i < sn {
            if i + an <= sn && (0..an).all(|k| s[i + k] == unsafe { *inp.add(a + k) }) {
                feed_c(&mut feed)?;
                i += an;
            } else {
                feed(s[i])?;
                i += 1;
            }
        }
    }
    if st.1 == 0 {
        return None;
    }
    Some(if st.2 > 4 { 0 } else { st.3 })
}

// Marks value t (<= 9999) as reached.
// SAFETY: hits is M.hits.
#[inline(always)]
unsafe fn mark(hits: *mut u16, t: u32) {
    let q = (t * 52429) >> 19;
    unsafe { *hits.add(q as usize) |= 1 << (t - 10 * q) };
}

// Calls f(c, bits) for each chunk c with new values in the listed rows, up
// to value lim (bits past it cleared), ascending.
// SAFETY: list[..nl] are rows.
#[inline(always)]
unsafe fn each_chunk(list: *const u8, nl: usize, lim: u32, mut f: impl FnMut(u32, u32)) {
    unsafe {
        let nw = (&raw const M.nw).cast::<u16>();
        for i in 0..nl {
            let r = *list.add(i) as u32;
            if 100 * r > lim {
                break;
            }
            for c in 10 * r..10 * r + 10 {
                let mut n = *nw.add(c as usize) as u32;
                if 10 * c + 9 > lim {
                    // Bits j with 10c + j <= lim: none once 10c > lim.
                    n &= (1u32 << (lim + 1).saturating_sub(10 * c).min(10)) - 1;
                }
                if n != 0 {
                    f(c, n);
                }
            }
        }
    }
}

// The integer types the const-A divides and multiplies work in: 10A bits.
trait Word:
    Copy
    + Eq
    + From<u16>
    + core::ops::BitOr<Output = Self>
    + core::ops::BitAnd<Output = Self>
    + core::ops::Add<Output = Self>
    + core::ops::Not<Output = Self>
    + core::ops::Shl<u32, Output = Self>
    + core::ops::Shr<u32, Output = Self>
{
    const ZERO: Self;
    const ONE: Self;
    fn low16(self) -> u16;
}
impl Word for u64 {
    const ZERO: Self = 0;
    const ONE: Self = 1;
    fn low16(self) -> u16 {
        self as u16
    }
}
impl Word for u128 {
    const ZERO: Self = 0;
    const ONE: Self = 1;
    fn low16(self) -> u16 {
        self as u16
    }
}

// Bits at f(i) for i in 0..n.
#[inline(always)]
fn bits<T: Word>(n: u32, f: impl Fn(u32) -> u32) -> T {
    let mut m = T::ZERO;
    for i in 0..n {
        m = m | T::ONE << f(i);
    }
    m
}

// Divide by A (2..=9) on the listed rows' new values. Target chunk q comes
// from chunks qA..qA+A-1: bit j of it is set iff bits jA..jA+A-1 of their
// concatenation x are not all 0. hi has the top bit of each A-bit field, lo
// the rest; the flags (at jA after a shift) are then packed together in
// four steps that each join pairs of groups.
// SAFETY: list[..nl] are rows.
#[inline(never)]
unsafe fn divs<const A: u32, T: Word>(list: *const u8, nl: usize) {
    unsafe {
        let hits = (&raw mut M.hits).cast::<u16>();
        let nw = (&raw const M.nw).cast::<u16>();
        let s = A - 1;
        let hi: T = bits::<T>(10, |j| j * A + s);
        let lo: T = bits::<T>(10 * A, |i| i) & !hi;
        let m1: T = bits::<T>(5, |i| 2 * i * A) | bits::<T>(5, |i| 2 * i * A + 1);
        let m2: T = bits::<T>(12, |i| 4 * (i / 4) * A + i % 4);
        let m3: T = bits::<T>(8, |i| i) | bits::<T>(2, |i| 8 * A + i);
        let mut next = 0;
        for i in 0..nl {
            let r = *list.add(i) as u32;
            // Chunks shared with the last row are done.
            let first = (10 * r / A).max(next);
            next = (10 * r + 9) / A + 1;
            for q in first..next {
                let p = nw.add((q * A) as usize);
                let mut x = T::ZERO;
                for t in 0..A {
                    x = x | T::from(*p.add(t as usize)) << (10 * t);
                }
                if x == T::ZERO {
                    continue;
                }
                let mut f = ((((x & lo) + lo) | x) & hi) >> s;
                f = (f | f >> s) & m1;
                f = (f | f >> (2 * s)) & m2;
                f = (f | f >> (4 * s)) & m3;
                f = f | f >> (8 * s);
                *hits.add(q as usize) |= f.low16() & 1023;
            }
        }
    }
}

// Multiply by A (2..=9) on the listed rows' new values up to lim. Chunk c's
// bit j goes to 10cA + jA: the 10 bits spread to stride A (the divide's
// packing run backwards) cover chunks cA..cA+A-1 exactly.
// SAFETY: list[..nl] are rows.
#[inline(never)]
unsafe fn muls<const A: u32, T: Word>(list: *const u8, nl: usize, lim: u32) {
    unsafe {
        let hits = (&raw mut M.hits).cast::<u16>();
        let s = A - 1;
        let g3: T = bits::<T>(4, |i| 4 + i);
        let g2: T = bits::<T>(2, |i| 2 + i) | bits::<T>(2, |i| 4 * A + 2 + i);
        let g1: T = bits::<T>(5, |i| 2 * i * A + 1);
        each_chunk(list, nl, lim, |c, n| {
            let mut y = T::from(n as u16);
            y = (y & !T::from(0x300)) | (y & T::from(0x300)) << (8 * s);
            y = (y & !g3) | (y & g3) << (4 * s);
            y = (y & !g2) | (y & g2) << (2 * s);
            y = (y & !g1) | (y & g1) << s;
            let p = hits.add((c * A) as usize);
            for i in 0..A {
                *p.add(i as usize) |= (y >> (10 * i)).low16() & 1023;
            }
        });
    }
}

// Presses button b on the listed rows' new values. Row r is chunks
// 10r..10r+9, values 100r..100r+99, loaded as two overlapping vectors
// (chunks 0..7 and 2..9).
// SAFETY: list[..nl] are rows; inp as in `solve`.
#[cfg_attr(target_os = "wasi", target_feature(enable = "simd128"))]
unsafe fn press(b: Btn, inp: *const u8, list: *const u8, nl: usize) -> Option<()> {
    unsafe {
        let hits = (&raw mut M.hits).cast::<u16>();
        let nw = (&raw const M.nw).cast::<u16>();
        let tab = (&raw mut M.tab).cast::<u16>();
        match b.kind {
            BKSP => {
                // 100r + 10j + d goes to 10r + j: bit j of chunk r.
                for i in 0..nl {
                    let r = *list.add(i) as usize;
                    let p = nw.add(10 * r);
                    let m = V::load(p).nonzero_mask() | V::load(p.add(2)).nonzero_mask() << 2;
                    *hits.add(r) |= m as u16;
                }
            }
            REP1 => {
                // In 100r + 10j + d: bit A moves to bit B in every chunk,
                // chunk A to chunk B in the row, and the row to r with its
                // digits A replaced. Leading zeros aren't digits: the tens
                // digit of 0..9, the digits of r = 0 and the tens of r < 10.
                let (a, bb) = (b.x, b.y);
                let (abit, one) = (V::splat(1 << a), V::splat(1));
                for i in 0..nl {
                    let r = *list.add(i) as u32;
                    let p = nw.add(10 * r as usize);
                    let mv = |n: V| n.andnot(abit).or(n.shr(a).and(one).shl(bb));
                    mv(V::load(p)).store(tab);
                    mv(V::load(p.add(2))).store(tab.add(2));
                    if a != 0 || r != 0 {
                        *tab.add(bb as usize) |= *tab.add(a as usize);
                        *tab.add(a as usize) = 0;
                    }
                    let t = (r * 103) >> 10;
                    let u = r - 10 * t;
                    let u2 = if u == a && r != 0 { bb } else { u };
                    let t2 = if t == a && t != 0 { bb } else { t };
                    let q = hits.add(10 * (10 * t2 + u2) as usize);
                    V::load(q).or(V::load(tab)).store(q);
                    V::load(q.add(2)).or(V::load(tab.add(2))).store(q.add(2));
                }
            }
            DIVS => match b.x {
                2 => divs::<2, u64>(list, nl),
                3 => divs::<3, u64>(list, nl),
                4 => divs::<4, u64>(list, nl),
                5 => divs::<5, u64>(list, nl),
                6 => divs::<6, u64>(list, nl),
                7 => divs::<7, u128>(list, nl),
                8 => divs::<8, u128>(list, nl),
                _ => divs::<9, u128>(list, nl),
            },
            MULS => match b.x {
                2 => muls::<2, u64>(list, nl, b.lim),
                3 => muls::<3, u64>(list, nl, b.lim),
                4 => muls::<4, u64>(list, nl, b.lim),
                5 => muls::<5, u64>(list, nl, b.lim),
                6 => muls::<6, u64>(list, nl, b.lim),
                7 => muls::<7, u128>(list, nl, b.lim),
                8 => muls::<8, u128>(list, nl, b.lim),
                _ => muls::<9, u128>(list, nl, b.lim),
            },
            APP1 => {
                // 10c + j goes to 100c + 10j + y: bit y of chunk 10c + j.
                let y = V::splat(1 << b.y);
                let (s0, s1) = (V::pow2(0), V::pow2(2));
                let zero = V::splat(0);
                each_chunk(list, nl, b.lim, |c, n| {
                    let p = hits.add(10 * c as usize);
                    let n = V::splat(n);
                    V::load(p).or(n.and(s0).ne(zero).and(y)).store(p);
                    let p = p.add(2);
                    V::load(p).or(n.and(s1).ne(zero).and(y)).store(p);
                });
            }
            DIVG => {
                let (a, m, s) = (b.x, b.y, b.z);
                each_chunk(list, nl, 9999, |c, n| {
                    let mut t = (10 * c * m) >> s;
                    let last = ((10 * c + 9) * m) >> s;
                    while t <= last {
                        // Bits j with t*A <= 10c + j < t*A + A.
                        let lo = (t * a).saturating_sub(10 * c);
                        let hi = (t * a + a - 10 * c).min(10);
                        if n >> lo & ((1 << (hi - lo)) - 1) != 0 {
                            mark(hits, t);
                        }
                        t += 1;
                    }
                });
            }
            OCT => {
                // Values 8m..8m+7 are bits 0..7 of chunk oct(m) (read as
                // decimal, m + 2 g1 + 36 g2 for octal digits g); 4 chunks
                // hold 5 such bytes.
                let mut next = 0;
                for i in 0..nl {
                    let r = *list.add(i) as u32;
                    if r > 40 {
                        break;
                    }
                    let first = (10 * r / 4).max(next);
                    next = (10 * r + 9) / 4 + 1;
                    for g in first..next {
                        let c = 4 * g;
                        let l = (nw.add(c as usize) as *const u64).read_unaligned();
                        let mut x = (l & 0x3FF)
                            | (l >> 6 & 0x3FF << 10)
                            | (l >> 12 & 0x3FF << 20)
                            | (l >> 18 & 0x3FF << 30);
                        if x == 0 {
                            continue;
                        }
                        if c > 405 {
                            // Only values below 4096.
                            x &= (1u64 << 4096u32.saturating_sub(10 * c).min(40)) - 1;
                        }
                        let m0 = c * 10 / 8;
                        for t in 0..5 {
                            let m = m0 + t;
                            let o = m + 2 * ((m >> 3) & 7) + 36 * (m >> 6);
                            *hits.add(o as usize) |= (x >> (8 * t)) as u16 & 0xFF;
                        }
                    }
                }
            }
            AFF => {
                // v = 10c + j goes to 10cx + jx + y: chunk cx + tab[j], bit
                // tab[10 + j].
                let (x, y) = (b.x, b.y);
                for j in 0..10 {
                    let t = j * x + y;
                    let q = t / 10;
                    *tab.add(j as usize) = q as u16;
                    *tab.add(10 + j as usize) = 1 << (t - 10 * q);
                }
                each_chunk(list, nl, b.lim, |c, mut n| {
                    let p = hits.add((c * x) as usize);
                    while n != 0 {
                        let j = n.trailing_zeros() as usize;
                        *p.add(*tab.add(j) as usize) |= *tab.add(10 + j);
                        n &= n - 1;
                    }
                });
            }
            _ => {
                let mut ok = true;
                each_chunk(list, nl, 9999, |c, mut n| {
                    while n != 0 {
                        let v = 10 * c + n.trailing_zeros();
                        match replace(v, inp, b.x as usize, b.y as usize, b.z as usize, b.w as usize) {
                            Some(t) => mark(hits, t),
                            None => ok = false,
                        }
                        n &= n - 1;
                    }
                });
                if !ok {
                    return None;
                }
            }
        }
        Some(())
    }
}

// Rows per batch: a round lists the rows with new values, then takes them
// a batch at a time, refreshing their new values and pressing every button
// on them, so values found during the round join the rows not yet pressed.
const BATCH: usize = 4;

// The sum of every value reachable, or None if the reference panics.
// SAFETY: inp[..len + 64] is readable; M is all zero.
#[cfg_attr(target_os = "wasi", target_feature(enable = "simd128"))]
unsafe fn solve(inp: *const u8, len: usize) -> Option<u32> {
    unsafe {
        let bs = reserve((len + 1) / 2 * size_of::<Btn>()).cast::<Btn>();
        let nb = buttons(inp, len, bs)?;
        alloc(nb * size_of::<Btn>());

        let hits = (&raw mut M.hits).cast::<u16>();
        let seen = (&raw mut M.seen).cast::<u16>();
        let nw = (&raw mut M.nw).cast::<u16>();
        let rows = (&raw mut M.list).cast::<u8>();
        *hits = 1;
        // New values of row r, two overlapping vectors.
        let new = move |r: usize| {
            let (h, s) = (hits.add(10 * r), seen.add(10 * r));
            (V::load(h).andnot(V::load(s)), V::load(h.add(2)).andnot(V::load(s.add(2))))
        };
        loop {
            let mut nr = 0;
            for r in 0..100 {
                let (n0, n1) = new(r);
                *rows.add(nr) = r as u8;
                nr += n0.or(n1).any() as usize;
            }
            if nr == 0 {
                break;
            }
            for i in (0..nr).step_by(BATCH) {
                let list = rows.add(i);
                let nl = BATCH.min(nr - i);
                for j in 0..nl {
                    let r = *list.add(j) as usize;
                    let (n0, n1) = new(r);
                    n0.store(nw.add(10 * r));
                    n1.store(nw.add(10 * r + 2));
                    let (h, s) = (hits.add(10 * r), seen.add(10 * r));
                    V::load(h).store(s);
                    V::load(h.add(2)).store(s.add(2));
                }
                for k in 0..nb {
                    press(*bs.add(k), inp, list, nl)?;
                }
            }
        }
        // Sum of the seen values: 10c per bit of chunk c, plus j for bit j.
        let mut sum = 0u32;
        for c in 0..1000 {
            let s = *seen.add(c) as u32;
            sum += 10 * c as u32 * s.count_ones()
                + (s & 0x2AA).count_ones()
                + 2 * (s & 0xCC).count_ones()
                + 4 * (s & 0xF0).count_ones()
                + 8 * (s & 0x300).count_ones();
        }
        Some(sum)
    }
}

// SAFETY: inp[..len] is the input, and the arena starts past it.
unsafe fn run(inp: *const u8, len: usize) -> u32 {
    unsafe {
        // The token scan reads up to 63 bytes past the input.
        reserve(64);
        match solve(inp, len) {
            Some(s) => s,
            None => fail(),
        }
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
    let arena: &mut [u128] = Box::leak(vec![0u128; (input.len() * 8 + (1 << 20)) / 16].into_boxed_slice());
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
    use super::M;
    use core::arch::wasm32::*;

    #[link(wasm_import_module = "wasi_snapshot_preview1")]
    unsafe extern "C" {
        fn fd_read(fd: u32, iovs: *const usize, iovs_len: usize, nread: *mut usize) -> u16;
        fn fd_write(fd: u32, iovs: *const usize, iovs_len: usize, nwritten: *mut usize) -> u16;
    }

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics (and of the stack below them).
        static __heap_base: u8;
    }

    const PAGE: usize = 65536;
    // The leaderboard caps input at 1 MiB; one spare byte detects more.
    const CAP: usize = 1 << 20;

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error traps.
    #[inline(always)]
    fn syscall(f: unsafe extern "C" fn(u32, *const usize, usize, *mut usize) -> u16, fd: u32, buf: *const u8, len: usize) -> usize {
        // SAFETY: iov and nio are only used here, single-threaded, through
        // raw pointers; WASI writes nio on success, and an error traps.
        unsafe {
            let iov = (&raw mut M.iov).cast::<usize>();
            let nio = &raw mut M.nio;
            *iov = buf.expose_provenance();
            *iov.add(1) = len;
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

    fn answer(mut n: u32) {
        // SAFETY: out is only used here, through raw pointers, i in 0..=11.
        let out = unsafe { &raw mut M.out }.cast::<u8>();
        let mut i = 11;
        unsafe {
            out.add(11).write(b'\n');
            loop {
                let q = n / 10;
                i -= 1;
                out.add(i).write(b'0' + (n - q * 10) as u8);
                n = q;
                if n == 0 {
                    break;
                }
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 12 - i;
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
