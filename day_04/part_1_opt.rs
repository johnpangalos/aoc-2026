#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_04_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so a
// normal run reads through one 4 KiB page.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The sum over the lines (as str::lines splits them) of each line's
// shortest period, '?' matching any colour: the smallest w such that, in
// every column i mod w, all the known bytes are the same. The reference
// compares bytes, so any byte other than '?' is a "colour". An empty line
// adds usize::MAX (the reference's starting minimum), wrapping as the
// 64-bit reference does in release builds.
//
// While every line is at most 8 bytes long (all of the real input's), each
// read goes through `chunk`, 64 bytes at a time with no per-line work at
// all. A longer line sends the rest of the input down the general per-line
// path (`lines`, as in part 2).

const Q: u8 = b'?';
const ONES: u64 = 0x0101_0101_0101_0101;
#[cfg(not(target_arch = "wasm32"))]
const LO: u64 = 0x7f7f_7f7f_7f7f_7f7f;
#[cfg(not(target_arch = "wasm32"))]
const HI: u64 = !LO;

// High bit of each zero byte of t (exactly, unlike the borrow trick).
#[cfg(not(target_arch = "wasm32"))]
#[inline(always)]
fn zero_bytes(t: u64) -> u64 {
    !(((t & LO) + LO) | t) & HI
}

// The shortest period of a line of len 1..=8 bytes, from the 8 bytes at
// its start (those past len are ignored). With y the line XOR '?' ('?' and
// the bytes past the line are then 0), two bytes clash if they differ and
// neither is 0; w is a period if no two bytes a multiple of w apart clash.
// w = len always is (no two bytes are len apart).
//
// On wasm all 28 pairs of byte positions are tested at once (two vectors
// of pairs), then all eight w against the pairs each one rules out.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
fn short_period(x: u64, len: usize) -> u64 {
    use core::arch::wasm32::*;
    let y = (x ^ Q as u64 * ONES) & u64::MAX >> (64 - 8 * len);
    let z = u64x2_splat(0);
    let a = u64x2_splat(y);
    // Pair n is (i, k), i < k, by distance then i; pairs 28..31 are (0, 0).
    let i1 = i8x16_shuffle::<0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4, 5, 0, 1, 2>(a, a);
    let k1 = i8x16_shuffle::<1, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 6, 7, 3, 4, 5>(a, a);
    let i2 = i8x16_shuffle::<3, 4, 0, 1, 2, 3, 0, 1, 2, 0, 1, 0, 0, 0, 0, 0>(a, a);
    let k2 = i8x16_shuffle::<6, 7, 4, 5, 6, 7, 5, 6, 7, 6, 7, 7, 0, 0, 0, 0>(a, a);
    let clash = |p: v128, q: v128| u8x16_bitmask(v128_and(u8x16_ne(p, q), u8x16_ne(u8x16_min(p, q), z))) as u32;
    let pairs = u32x4_splat(clash(i1, k1) | clash(i2, k2) << 16);
    // Lane w - 1: the pairs a multiple of w apart, for w in 1..=8.
    let lo = u32x4_eq(v128_and(pairs, u32x4(0xfff_ffff, 0x63c_1f80, 0x603_e000, 0x3c_0000)), z);
    let hi = u32x4_eq(v128_and(pairs, u32x4(0x1c0_0000, 0x600_0000, 0x800_0000, 0)), z);
    (u16x8_bitmask(i16x8_narrow_i32x4(lo, hi)).trailing_zeros() + 1) as u64
}

// Natively: the distances d (bit d) at which bytes clash, then the first w
// none of whose multiples is one (byte w - 1 of MULTIPLES: the multiples
// of w among 1..=7).
#[cfg(not(target_arch = "wasm32"))]
fn short_period(x: u64, len: usize) -> u64 {
    const MULTIPLES: u64 = u64::from_le_bytes([0xfe, 0x54, 0x48, 0x10, 0x20, 0x40, 0x80, 0]);
    let y = (x ^ Q as u64 * ONES) & u64::MAX >> (64 - 8 * len);
    let mut d_set = 0;
    for d in 1..8 {
        let b = y >> (8 * d);
        let clash = !zero_bytes(y ^ b) & !zero_bytes(y) & !zero_bytes(b) & HI;
        d_set |= ((clash != 0) as u64) << d;
    }
    (zero_bytes(d_set * ONES & MULTIPLES).trailing_zeros() / 8 + 1) as u64
}

// ---- Lines over 8 bytes: as in part 2.

// Bytes per block: one v128 on wasm, one u64 natively.
#[cfg(target_arch = "wasm32")]
const B: usize = 16;
#[cfg(not(target_arch = "wasm32"))]
const B: usize = 8;

// Compares the B bytes at `cur` (a row) with those at `prev` (what the ring
// holds for those columns), writes the merged colours to `out` and returns
// whether any column holds two different colours. out may equal prev.
//
// SAFETY: B bytes must be readable at prev and cur and writable at out.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn block(prev: *const u8, cur: *const u8, out: *mut u8) -> bool {
    use core::arch::wasm32::*;
    let (a, b) = unsafe { (v128_load(prev.cast()), v128_load(cur.cast())) };
    let q = u8x16_splat(Q);
    let known = u8x16_ne(b, q);
    let clash = v128_and(v128_and(u8x16_ne(a, q), known), u8x16_ne(a, b));
    unsafe { v128_store(out.cast(), v128_bitselect(b, a, known)) };
    v128_any_true(clash)
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn block(prev: *const u8, cur: *const u8, out: *mut u8) -> bool {
    const QS: u64 = Q as u64 * ONES;
    // High bit of each byte of v that is not zero.
    let nz = |v: u64| ((v & LO).wrapping_add(LO) | v) & HI;
    let (a, b) = unsafe { (prev.cast::<u64>().read_unaligned(), cur.cast::<u64>().read_unaligned()) };
    let known = nz(b ^ QS);
    let clash = nz(a ^ QS) & known & nz(a ^ b);
    let sel = (known >> 7) * 0xff;
    unsafe { out.cast::<u64>().write_unaligned(a ^ (a ^ b) & sel) };
    clash != 0
}

// Whether s[..n] has period w (0 < w < n), row by row: `ring` holds, per
// column, the last colour seen in it ('?' if none).
//
// SAFETY: s[..n] readable, ring[..w.max(B)] writable, the two disjoint.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn fits(s: *const u8, n: usize, w: usize, ring: *mut u8) -> bool {
    // Row 0 is its own ring; after row 1, ring[..w] holds every column.
    let mut prev = s;
    let mut row = w;
    while row < n {
        let m = (n - row).min(w);
        // SAFETY: row + m <= n, and m <= w columns of prev/ring.
        unsafe {
            let cur = s.add(row);
            if m >= B {
                // Whole blocks, then one more ending at m (overlapping the
                // previous one: merging a column twice changes nothing).
                let mut j = 0;
                while j + B < m {
                    if block(prev.add(j), cur.add(j), ring.add(j)) {
                        return false;
                    }
                    j += B;
                }
                if block(prev.add(m - B), cur.add(m - B), ring.add(m - B)) {
                    return false;
                }
            } else {
                for j in 0..m {
                    let (a, b) = (*prev.add(j), *cur.add(j));
                    if a != b && a != Q && b != Q {
                        return false;
                    }
                    *ring.add(j) = if b != Q { b } else { a };
                }
            }
        }
        prev = ring;
        row += w;
    }
    true
}

// The shortest period of s[..n], n > 0.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline(never)]
unsafe fn long_period(s: *const u8, n: usize, ring: *mut u8) -> u64 {
    for w in 1..n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
    }
    n as u64
}

// ---- Lines.

// How far past the data the line scan reads.
const SLACK: usize = 64;

// The '\n' among the GROUP bytes at p: bit i * NL_BIT for byte i.
#[cfg(target_arch = "wasm32")]
const GROUP: usize = 64;
#[cfg(target_arch = "wasm32")]
const NL_BIT: u32 = 1;
#[cfg(not(target_arch = "wasm32"))]
const GROUP: usize = 8;
#[cfg(not(target_arch = "wasm32"))]
const NL_BIT: u32 = 8;

// SAFETY: GROUP bytes readable at p.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn newlines(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let nl = |k: usize| {
        let v = unsafe { v128_load(p.add(16 * k).cast()) };
        u8x16_bitmask(u8x16_eq(v, u8x16_splat(b'\n'))) as u64
    };
    nl(0) | nl(1) << 16 | nl(2) << 32 | nl(3) << 48
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn newlines(p: *const u8) -> u64 {
    zero_bytes(unsafe { p.cast::<u64>().read_unaligned() } ^ 0x0a0a_0a0a_0a0a_0a0a)
}

// What a line adds to the total. The line is buf[c..end] (a '\r' before a
// '\n' already dropped); ring is scratch for a long line.
//
// SAFETY: buf[c..end + 8] readable; ring[..(end - c).max(B)] writable and
// disjoint from the line.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn line(buf: *const u8, c: usize, end: usize, ring: *mut u8) -> u64 {
    let len = end - c;
    if len.wrapping_sub(1) < 8 {
        short_period(unsafe { buf.add(c).cast::<u64>().read_unaligned() }, len)
    } else if len == 0 {
        u64::MAX
    } else {
        unsafe { long_period(buf.add(c), len, ring) }
    }
}

// Adds every line ending in buf[..n] to total; returns where the line left
// unfinished starts. Every '\n' is found GROUP bytes at a time, a fixed
// stride, so no load waits on the line before.
//
// SAFETY: buf[..n + SLACK] readable; ring as for `line`, for any line
// here, and disjoint from buf[..n + SLACK].
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn lines(buf: *const u8, n: usize, ring: *mut u8, total: &mut u64) -> usize {
    let mut c = 0;
    let mut sum = 0u64;
    let mut pos = 0;
    while pos < n {
        // SAFETY: pos < n, so the GROUP bytes at pos are readable.
        let mut m = unsafe { newlines(buf.add(pos)) };
        if n - pos < GROUP {
            m &= (1 << ((n - pos) as u32 * NL_BIT)) - 1;
        }
        while m != 0 {
            let j = pos + (m.trailing_zeros() / NL_BIT) as usize;
            m &= m - 1;
            // SAFETY: c <= j < n.
            let cr = j > c && unsafe { *buf.add(j - 1) } == b'\r';
            sum = sum.wrapping_add(unsafe { line(buf, c, j - cr as usize, ring) });
            c = j + 1;
        }
        pos += GROUP;
    }
    *total = total.wrapping_add(sum);
    c
}


// ---- 64 bytes at a time, for lines of at most 8 bytes.
//
// Windows of 64 bytes, 55 apart: each counts the lines whose '\n' falls in
// its last 55 bytes (the first window: all 64), so a line of at most 8
// bytes (9 with a '\r') lies wholly in the window that counts it. A '\n'
// after 9 bytes with no '\n' ends a longer line: the whole read then goes
// down the general path instead.
//
// Bit i of a mask is byte i of the window. With LF the '\n' and S the line
// starts (one past each '\n', and bit 0), the interior I = LF - S has the
// bits of every line's bytes ('\r' included): per line, 2^e - 2^s is bits
// s..e-1. Adding any F with F within I carries into a line's '\n' bit iff
// F has a bit in that line, so (I + F) & LF flags, at each '\n', the lines
// F hits.
//
// c_d marks the bytes i holding a colour whose line also holds a different
// colour at i + d. Period w fails a line iff some c_d, d a multiple of w
// below the line's length, hits it: F_w = c_w | c_2w | ... For a line of
// at most 8 bytes, d < 8 and w = len always fits, so its period is
// 1 + (the number of t in 1..=7 with every w <= t failing). Failing w
// implies failing its divisors, which shortens those ANDs.

// Bits for the 64 bytes at p equal to c.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn eqb(p: *const u8, c: u8) -> u64 {
    use core::arch::wasm32::*;
    let m = |k: usize| {
        let v = unsafe { v128_load(p.add(16 * k).cast()) };
        u8x16_bitmask(u8x16_eq(v, u8x16_splat(c))) as u64
    };
    m(0) | m(1) << 16 | m(2) << 32 | m(3) << 48
}

// Bits for the bytes p[i], i < 64, equal to p[i + d], d in 1..=7. The
// shifted vectors are cut from the aligned ones (pure shuffles, no loads),
// so Cranelift computes each next to its use instead of keeping 28 loads
// alive across the block.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn eqs(p: *const u8, d: usize) -> u64 {
    use core::arch::wasm32::*;
    let v: [v128; 5] = core::array::from_fn(|k| unsafe { v128_load(p.add(16 * k).cast()) });
    macro_rules! sh {
        ($a:expr, $b:expr, $($i:literal)*) => { i8x16_shuffle::<$($i),*>($a, $b) };
    }
    let m = |k: usize| {
        let (a, b) = (v[k], v[k + 1]);
        let s = match d {
            1 => sh!(a, b, 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16),
            2 => sh!(a, b, 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17),
            3 => sh!(a, b, 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18),
            4 => sh!(a, b, 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19),
            5 => sh!(a, b, 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20),
            6 => sh!(a, b, 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21),
            _ => sh!(a, b, 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22),
        };
        u8x16_bitmask(u8x16_eq(a, s)) as u64
    };
    m(0) | m(1) << 16 | m(2) << 32 | m(3) << 48
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn eqb(p: *const u8, c: u8) -> u64 {
    (0..64).fold(0, |m, i| m | ((unsafe { *p.add(i) } == c) as u64) << i)
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn eqs(p: *const u8, d: usize) -> u64 {
    (0..64).fold(0, |m, i| m | ((unsafe { *p.add(i) == *p.add(i + d) }) as u64) << i)
}

// How far past the data `chunk` reads; those bytes must be '?'.
const PAD: usize = 80;

// Adds what the complete lines of buf[..n] add to the total, unless one of
// them is over 8 bytes: then it returns false (total is then partly
// summed). buf starts at a line start.
//
// SAFETY: buf[..n + PAD] readable, buf[n..n + PAD] all '?'.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline(always)]
unsafe fn chunk(buf: *const u8, n: usize, total: &mut u64) -> bool {
    let (mut sum, mut empty, mut long) = (0u64, 0u64, 0u64);
    // The '\n' this window counts.
    let mut cm = !0u64;
    let mut base = 0;
    loop {
        // SAFETY: base < n, so p[..80] is within buf[..n + PAD].
        let p = unsafe { buf.add(base) };
        let (lf, cr, q) = unsafe { (eqb(p, b'\n'), eqb(p, b'\r'), eqb(p, Q)) };
        // A '\r' right before a '\n' is no colour (str::lines drops it).
        let crs = cr & lf >> 1;
        let s = lf << 1 | 1;
        let i = lf.wrapping_sub(s);
        let lfc = lf & cm;
        // A '\n' after 9 bytes with no '\n' ends a long line.
        let a = !lf << 1;
        let mut r = a & a << 1;
        r &= r << 2;
        r &= r << 4;
        long |= r & a << 8 & lfc;
        // Colours, and those in lines.
        let kn = !(q | crs);
        let k = i & kn;
        // v: no '\n' in (i, i + d].
        let mut v = !0u64;
        let mut c = [0u64; 8];
        macro_rules! clash {
            ($($d:literal)*) => {$(
                v &= !(lf >> $d);
                c[$d] = k & kn >> $d & v & !unsafe { eqs(p, $d) };
            )*};
        }
        clash!(1 2 3 4 5 6 7);
        let f = [c[1] | c[2] | c[3] | c[4] | c[5] | c[6] | c[7], c[2] | c[4] | c[6], c[3] | c[6], c[4], c[5], c[6], c[7]];
        let h = f.map(|f| i.wrapping_add(f) & lfc);
        // Lines failing every w <= t, for t = 1..=7 (h[w - 1] for w).
        let g3 = h[1] & h[2];
        let g4 = h[2] & h[3];
        let g6 = h[3] & h[4] & h[5];
        let g = [h[0], h[1], g3, g4, g4 & h[4], g6, g6 & h[6]];
        sum += g.iter().fold(lfc.count_ones(), |a, x| a + x.count_ones()) as u64;
        empty += (lfc & (s | (s & crs) << 1)).count_ones() as u64;
        base += 55;
        cm = !0 << 9;
        if base + 9 >= n {
            break;
        }
    }
    // An empty line, counted 1, adds usize::MAX instead.
    *total = total.wrapping_add(sum).wrapping_add(empty.wrapping_mul(u64::MAX - 1));
    long == 0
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

// Reads stdin through `read` (fd_read-like: fills up to len bytes at p,
// returns how many, 0 at the end) into buf, up to PIECE bytes at a time,
// and sums with `chunk` while the lines stay short. At the first long line
// it hands what it holds (buf[..n], from a line start) and the total so far
// to `rest`, which finishes on the general path.
//
// SAFETY: buf[..8 + PIECE + PAD] writable; `read` writes only within the
// range it is given and returns at most len.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn solve(
    buf: *mut u8,
    mut read: impl FnMut(*mut u8, usize) -> usize,
    rest: impl FnOnce(*const u8, usize, u64) -> u64,
) -> u64 {
    let (mut keep, mut total) = (0, 0u64);
    loop {
        // While `chunk` succeeds, the unfinished line kept is under 9
        // bytes (it would be long otherwise).
        let got = read(unsafe { buf.add(keep) }, PIECE);
        if got == 0 {
            break;
        }
        let n = keep + got;
        // SAFETY: n <= 8 + PIECE, so the pad fits.
        unsafe { buf.add(n).write_bytes(Q, PAD) };
        let before = total;
        let m = unsafe { last_start(buf, n) };
        // The line left unfinished is kept for the next read, if short.
        if !unsafe { chunk(buf, n, &mut total) } || n - m > 8 {
            return rest(buf, n, before);
        }
        keep = n - m;
        // SAFETY: keep < 9; copy handles the overlap.
        unsafe { core::ptr::copy(buf.add(m), buf, keep) };
    }
    if keep > 0 {
        // The last line, with no '\n' (so a '\r' ending it stays).
        // SAFETY: buf[..8] is within buf.
        total = total.wrapping_add(short_period(unsafe { buf.cast::<u64>().read_unaligned() }, keep));
    }
    total
}

// Bytes per read: the buffer less the kept line (under 9 bytes) and the pad.
#[cfg(target_os = "wasi")]
const PIECE: usize = wasi::BUF - 8 - PAD;
#[cfg(not(target_os = "wasi"))]
const PIECE: usize = 4096 - 36 - 8 - PAD;

// The general path over buf[..n] (from a line start, every line ending in
// '\n' but maybe the last), added to total.
//
// SAFETY: buf[..n + SLACK] readable; ring[..n.max(B)] writable, disjoint.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
unsafe fn general(buf: *const u8, n: usize, ring: *mut u8, mut total: u64) -> u64 {
    let c = unsafe { lines(buf, n, ring, &mut total) };
    if c < n {
        total = total.wrapping_add(unsafe { line(buf, c, n, ring) });
    }
    total
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    // Reads of uneven sizes, so lines and "\r\n" get split between them.
    const SIZES: [usize; 8] = [PIECE, 1, 7, 100, 64, 63, 65, 3000];
    let pos = core::cell::Cell::new(0);
    let mut k = 0;
    let mut buf = vec![0u8; 8 + PIECE + PAD];
    let total = unsafe {
        solve(
            buf.as_mut_ptr(),
            |p, len| {
                let n = len.min(SIZES[k % SIZES.len()]).min(input.len() - pos.get());
                k += 1;
                core::ptr::copy_nonoverlapping(input[pos.get()..].as_ptr(), p, n);
                pos.set(pos.get() + n);
                n
            },
            |b, n, total| {
                // b[..n], then the rest of the input, then the ring.
                let mut big: Vec<u8> = core::slice::from_raw_parts(b, n).to_vec();
                big.extend_from_slice(&input[pos.get()..]);
                let len = big.len();
                big.resize(len + SLACK + 8, 0);
                let mut ring = vec![0u8; len + B];
                general(big.as_ptr(), len, ring.as_mut_ptr(), total)
            },
        )
    };
    aoc::answer(total);
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{B, SLACK, general, solve};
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
    pub const BUF: usize = 4096 - 36;

    // All mutable state in one page-aligned static, the read buffer last:
    // a normal run touches this one 4 KiB page. Fresh memory is zero: no
    // data segment.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        buf: [u8; BUF],
    }
    const _: () = assert!(core::mem::size_of::<State>() == 4096);
    static mut ST: State = State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24], buf: [0; BUF] };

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

    // The long-line path: buf[..n] and the rest of the input go past the
    // statics (memory grown as it fills), then the general solve. Rare, so
    // it may touch pages freely.
    #[inline(never)]
    fn rest(buf: *const u8, n: usize, total: u64) -> u64 {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate.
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
        // The ring past the scan's reads; a line is at most len bytes.
        let ring = (len + SLACK + B) & !(B - 1);
        reach(base + ring + len + B);
        // SAFETY: big[..len + SLACK] and big[ring..ring + len + B] exist,
        // disjoint.
        unsafe { general(big, len, big.add(ring), total) }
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
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let total = unsafe {
            solve(
                buf,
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
        answer(total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve_all(input: &[u8]) -> u64 {
        let mut buf = input.to_vec();
        buf.resize(input.len() + SLACK + 8, 0);
        let mut ring = vec![0; input.len() + B];
        unsafe { general(buf.as_ptr(), input.len(), ring.as_mut_ptr(), 0) }
    }

    #[test]
    fn example_1() {
        assert_eq!(solve_all(include_bytes!("example.txt")), 16);
    }
}
