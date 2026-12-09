#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_08_part_2"
edition = "2024"
# Smaller than 3 and a little faster too (the solve looped 10000 times in
# a throwaway build: ~0.33 against ~0.37 us a run).
[profile.release]
opt-level = "s"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]
#![cfg_attr(target_arch = "wasm32", feature(wasm_numeric_instr))]

// Natively this reads through aoc.rs; on wasm it has its own I/O (below),
// so a run touches one 4 KiB page: the iovec, the input and the answer.
#[cfg(not(target_os = "wasi"))]
#[allow(dead_code, unused_imports)]
#[path = "../aoc.rs"]
mod aoc;

// No string is built: every letter is traced back to the seed, a run of
// letters at a time. With a seed of L letters, step n appends letters
// L + T(n-1) + 1 ..= L + T(n) (T(n) = n(n+1)/2), and its kth letter is
// letter 2n - k, so letters k..k+c-1 of step n's block are letters
// 2n-k-c+1 ..= 2n-k read backwards. `emit` follows such a run down whole
// and splits it only where it crosses a block edge (or the seed's end).
//
// Part 2 (part_1_opt.rs but for SHIFT): the password starts 10^14
// letters further on.

const SHIFT: u64 = 100_000_000_000_000;

#[cold]
#[inline(never)]
fn bad() -> ! {
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    panic!("bad input");
}

// T(m) for m <= TRI_MAX, the largest m whose T(m) fits a u64. (Halving
// the even factor first keeps the product in range: no u128, which on
// wasm32 is a call to __multi3.)
const TRI_MAX: u64 = 6_074_000_999;
#[inline(always)]
fn tri(m: u64) -> u64 {
    if m & 1 == 0 { m / 2 * (m + 1) } else { (m + 1) / 2 * m }
}

// For q >= 1: the m with T(m) < q <= T(m) + m + 1 (letter L + q is in
// step m + 1), and T(m). That is m + 1/2 < sqrt(2q + 1/4) <= m + 3/2, so
// m = floor(sqrt(2q) - 1/2) but within a hair of a block edge. An f64
// square root gives that to within one; the loops make it exact (they
// rarely run). m stays within 0..=TRI_MAX: q <= u64::MAX < T(TRI_MAX + 1).
#[inline(always)]
fn step(q: u64) -> (u64, u64) {
    let x = 2.0 * q as f64;
    #[cfg(target_arch = "wasm32")]
    let root = core::arch::wasm32::f64_sqrt(x);
    #[cfg(not(target_arch = "wasm32"))]
    let root = x.sqrt();
    let est = (root - 0.5) as u64;
    let mut m = if est > TRI_MAX { TRI_MAX } else { est };
    let mut t = tri(m);
    while t >= q {
        m -= 1;
        t -= m + 1;
    }
    while q - t > m + 1 {
        m += 1;
        t += m;
    }
    (m, t)
}

// Writes letters a, a+1, ..., a+len-1 (1-based; a + len - 1 <= u64::MAX)
// of the string grown from seed[..l] to dst, dst+dir, dst+2*dir, ...
//
// SAFETY: seed[..l] readable; dst + dir*i writable for i < len; the
// letters exist (l >= 2, or none is past letter 2l).
unsafe fn emit(seed: *const u8, l: u64, mut a: u64, mut len: u64, mut dst: *mut u8, dir: isize) {
    while len != 0 {
        let c;
        if a <= l {
            c = len.min(l - a + 1);
            let src = unsafe { seed.add(a as usize - 1) };
            for i in 0..c as usize {
                unsafe { *dst.offset(dir * i as isize) = *src.add(i) };
            }
        } else {
            let q = a - l;
            let (m, t) = step(q);
            // Letter a is the kth of step n = m + 1: letter 2n - k.
            let k = q - t;
            c = len.min(m + 2 - k);
            let top = 2 * m + 2 - k;
            unsafe { emit(seed, l, top - c + 1, c, dst.offset(dir * (c as isize - 1)), -dir) };
        }
        len -= c;
        // May wrap to 0 past the last letter, u64::MAX; len is 0 then.
        a = a.wrapping_add(c);
        dst = dst.wrapping_offset(dir * c as isize);
    }
}

// ---- Parsing, as the reference does it: three non-blank lines, trimmed
// of ASCII whitespace, starting "Seed:", "Password start:" and "Password
// length:", the values after them trimmed too.

#[inline(always)]
fn ws_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r')
}

// The next non-blank line from t[*i..], trimmed, as (start, end).
#[inline(always)]
fn next_line(t: &[u8], i: &mut usize) -> Option<(usize, usize)> {
    while *i < t.len() {
        let mut s = *i;
        let mut e = s;
        while e < t.len() && t[e] != b'\n' {
            e += 1;
        }
        *i = e + 1;
        while s < e && ws_byte(t[s]) {
            s += 1;
        }
        while e > s && ws_byte(t[e - 1]) {
            e -= 1;
        }
        if s < e {
            return Some((s, e));
        }
    }
    None
}

// The next line, which must start with the n bytes of `lo` then `hi`
// (little-endian; immediates, as a byte string would be a data segment),
// and what follows them, trimmed.
#[inline(always)]
fn field(t: &[u8], i: &mut usize, lo: u64, hi: u64, n: usize) -> (usize, usize) {
    let Some((mut s, e)) = next_line(t, i) else { bad() };
    if e - s < n {
        bad();
    }
    for k in 0..n {
        let want = if k < 8 { lo >> (8 * k) } else { hi >> (8 * (k - 8)) };
        if t[s + k] != want as u8 {
            bad();
        }
    }
    s += n;
    while s < e && ws_byte(t[s]) {
        s += 1;
    }
    (s, e)
}

// A u64 as str::parse reads one: an optional '+', then digits.
#[inline(always)]
fn number(t: &[u8], (mut s, e): (usize, usize)) -> u64 {
    if s < e && t[s] == b'+' {
        s += 1;
    }
    if s == e {
        bad();
    }
    let mut v: u64 = 0;
    while s < e {
        let d = t[s].wrapping_sub(b'0') as u64;
        if d > 9 || v > (u64::MAX - d) / 10 {
            bad();
        }
        v = v * 10 + d;
        s += 1;
    }
    v
}

const PASSWORD: u64 = u64::from_le_bytes(*b"Password");

// The seed (offset and length in t), the number of letters before the
// password, and its length: the general parser.
#[inline(always)]
fn parse_slow(t: &[u8]) -> (usize, u64, u64, u64) {
    let mut i = 0;
    let (s, e) = field(t, &mut i, SEED, 0, 5);
    for &b in &t[s..e] {
        if !b.is_ascii_lowercase() {
            bad();
        }
    }
    let start = number(t, field(t, &mut i, PASSWORD, START, 15));
    let length = number(t, field(t, &mut i, PASSWORD, LENGTH, 16));
    if next_line(t, &mut i).is_some() {
        bad();
    }
    finish(s, e, start, length)
}

const SEED: u64 = u64::from_le_bytes(*b"Seed:\0\0\0");
const START: u64 = u64::from_le_bytes(*b" start:\0");
const LENGTH: u64 = u64::from_le_bytes(*b" length:");

#[inline(always)]
fn finish(s: usize, e: usize, start: u64, length: u64) -> (usize, u64, u64, u64) {
    if start == 0 {
        bad();
    }
    let l = (e - s) as u64;
    // Letters 1..=last must exist: their numbers fit a u64, and a seed
    // under 2 letters can't run step 2 (a 1-letter one gets 2 letters).
    let Some(before) = (start - 1).checked_add(SHIFT) else { bad() };
    let Some(last) = before.checked_add(length) else { bad() };
    if l < 2 && last > 2 * l {
        bad();
    }
    (s, l, before, length)
}

// ---- The fast parser, for inputs of up to 64 bytes (the real one has
// 58): the same rules on bit masks of the bytes (bit i: byte i), found
// with SIMD, in place of byte loops. Bytes past the input are read but
// masked off, whatever they hold.

// Bytes from p on, bytes before e (p, e <= 64 + 1).
#[inline(always)]
fn from(p: usize) -> u64 {
    if p < 64 { !0 << p } else { 0 }
}
#[inline(always)]
fn below(e: usize) -> u64 {
    if e < 64 { (1 << e) - 1 } else { !0 }
}

// Masks of t[..64]: '\n', ASCII whitespace (as trim_ascii has it: not
// '\x0b') and lowercase letters.
//
// SAFETY: t[..64] readable.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn masks(t: *const u8) -> (u64, u64, u64) {
    use core::arch::wasm32::*;
    let (mut nl, mut ws, mut lo) = (0, 0, 0);
    for q in 0..4 {
        let v = unsafe { v128_load(t.add(16 * q).cast()) };
        let bits = |m| (i8x16_bitmask(m) as u64) << (16 * q);
        nl |= bits(i8x16_eq(v, u8x16_splat(b'\n')));
        // '\t' to '\r' but '\x0b', or ' '.
        let ctl = v128_andnot(u8x16_lt(u8x16_sub(v, u8x16_splat(9)), u8x16_splat(5)), i8x16_eq(v, u8x16_splat(11)));
        ws |= bits(v128_or(ctl, i8x16_eq(v, u8x16_splat(b' '))));
        lo |= bits(u8x16_lt(u8x16_sub(v, u8x16_splat(b'a')), u8x16_splat(26)));
    }
    (nl, ws, lo)
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn masks(t: *const u8) -> (u64, u64, u64) {
    let (mut nl, mut ws, mut lo) = (0, 0, 0);
    for i in 0..64 {
        let b = unsafe { *t.add(i) };
        nl |= ((b == b'\n') as u64) << i;
        ws |= (ws_byte(b) as u64) << i;
        lo |= (b.is_ascii_lowercase() as u64) << i;
    }
    (nl, ws, lo)
}

// In the masks (nl: line ends, content: non-whitespace, bit i for byte
// i of t), the next non-blank line from byte p on: its first n bytes must
// be those of `lo` then `hi`. Returns the value after them (start, end),
// trimmed, and where the line ends.
//
// SAFETY: t[..80] readable. (A plain function: a closure over the masks
// kept them in memory, on the shadow stack.)
#[inline(always)]
fn fast_field(t: &[u8], nl: u64, content: u64, p: usize, lo: u64, hi: u64, n: usize) -> (usize, usize, usize) {
    let c = (content & from(p)).trailing_zeros() as usize;
    if c >= 64 {
        bad();
    }
    let e = (nl & from(c)).trailing_zeros() as usize;
    let te = 64 - (content & below(e)).leading_zeros() as usize;
    if te - c < n {
        bad();
    }
    let mask = |k: usize| if k >= 8 { !0 } else { (1u64 << (8 * k)) - 1 };
    let w0 = u64::from_le_bytes(t[c..c + 8].try_into().unwrap());
    let w1 = u64::from_le_bytes(t[c + 8..c + 16].try_into().unwrap());
    if (w0 ^ lo) & mask(n) | (w1 ^ hi) & mask(n.saturating_sub(8)) != 0 {
        bad();
    }
    let vs = ((content & from(c + n)).trailing_zeros() as usize).min(te);
    (vs, te, e)
}

// parse_slow on t[..len], len <= 64.
//
// SAFETY: t[..80] readable.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn parse_fast(t: &[u8], len: usize) -> (usize, u64, u64, u64) {
    let (nl, ws, lo) = unsafe { masks(t.as_ptr()) };
    // Lines end at '\n' or at len; the bytes past len are no content.
    let nl = nl | from(len);
    let content = !ws & below(len);
    let (s, e, end) = fast_field(t, nl, content, 0, SEED, 0, 5);
    let range = from(s) & below(e);
    if lo & range != range {
        bad();
    }
    let (vs, ve, end) = fast_field(t, nl, content, end + 1, PASSWORD, START, 15);
    let start = number(t, (vs, ve));
    let (vs, ve, end) = fast_field(t, nl, content, end + 1, PASSWORD, LENGTH, 16);
    let length = number(t, (vs, ve));
    if content & from(end + 1) != 0 {
        bad();
    }
    finish(s, e, start, length)
}

// The password's first letter: before + 1, which only passes u64::MAX
// when the password is empty (and the letter unused).
#[inline(always)]
fn first(before: u64) -> u64 {
    before.wrapping_add(1)
}

// The parser for t[..len]; t holds 80 bytes more.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
fn parse(t: &[u8], len: usize) -> (usize, u64, u64, u64) {
    if len <= 64 {
        // SAFETY: as parse_fast needs.
        unsafe { parse_fast(t, len) }
    } else {
        parse_slow(&t[..len])
    }
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    let mut t = input.to_vec();
    t.resize(input.len() + 80, 0);
    let (s, l, before, length) = parse(&t, input.len());
    let mut out = vec![0u8; usize::try_from(length).unwrap() + 1];
    unsafe { emit(t[s..].as_ptr(), l, first(before), length, out.as_mut_ptr(), 1) };
    *out.last_mut().unwrap() = b'\n';
    use std::io::Write;
    std::io::stdout().write_all(&out).unwrap();
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{bad, emit, first, parse};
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

    // The only static: the iovec and the byte count. It sits right after
    // the 16 KiB stack, on a 4 KiB boundary, and the input and then the
    // answer follow it from __heap_base, so a normal run touches that one
    // page. Fresh memory is zero: no data segment.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
    }
    static mut ST: State = State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0 };

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error, or a count over len, traps.
    #[inline(always)]
    fn syscall(
        f: unsafe extern "C" fn(u32, *const Iovec, usize, *mut usize) -> u16,
        fd: u32,
        buf: *const u8,
        len: usize,
    ) -> usize {
        // SAFETY: ST is only used here, single-threaded, through raw
        // pointers; WASI writes nio on success, and an error traps.
        unsafe {
            let iov = &raw mut ST.iov;
            let nio = &raw mut ST.nio;
            iov.write(Iovec { buf, len });
            if f(fd, iov, 1, nio) != 0 || *nio > len {
                bad();
            }
            *nio
        }
    }

    // Grows memory until its first `end` bytes exist.
    #[inline(always)]
    fn reach(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            bad();
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        bad()
    }

    // SIMD on, so the fast parser inlines here (a call to it would pass
    // its results through the shadow stack: a fresh page).
    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate.
        let base = (&raw const __heap_base).expose_provenance();
        let mem: *mut u8 = core::ptr::with_exposed_provenance_mut(base);
        let mut len = 0;
        loop {
            if len > CAP {
                bad();
            }
            reach(base + len + 1);
            let room = memory_size(0) * PAGE - (base + len);
            // SAFETY: mem[len..len + room] is inside memory, past the statics.
            let got = syscall(fd_read, 0, unsafe { mem.add(len) }, room.min(CAP + 1 - len));
            if got == 0 {
                break;
            }
            len += got;
        }
        // The parser reads up to 80 bytes past the input (fresh memory,
        // nothing else's).
        reach(base + len + 80);
        let (s, l, before, length) = {
            // SAFETY: mem[..len + 80] exists (above), and isn't written
            // while t lives.
            let t = unsafe { core::slice::from_raw_parts(mem, len + 80) };
            parse(t, len)
        };
        // The password and its newline go right after the input.
        let Some(n) = usize::try_from(length).ok().and_then(|n| n.checked_add(1)) else { bad() };
        let Some(end) = (base + len).checked_add(n) else { bad() };
        reach(end);
        // SAFETY: out[..n] is inside memory, past the input; the letters
        // exist (parse checked).
        let out = unsafe { mem.add(len) };
        unsafe {
            emit(mem.add(s), l, first(before), length, out, 1);
            out.add(n - 1).write(b'\n');
        }
        let mut p = out.cast_const();
        let mut left = n;
        while left != 0 {
            let w = syscall(fd_write, 1, p, left);
            if w == 0 {
                bad();
            }
            // SAFETY: w <= left.
            p = unsafe { p.add(w) };
            left -= w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri128(m: u128) -> u128 {
        m * (m + 1) / 2
    }

    // step(q) against exact u128 arithmetic at and around every block edge
    // T(m) for small m, near 2^50 (where the f64 estimate stops being
    // exact) and up to u64::MAX.
    #[test]
    fn step_is_exact() {
        let check = |q: u128| {
            let (m, t) = step(q as u64);
            let m128 = m as u128;
            assert!(tri128(m128) < q && q <= tri128(m128 + 1), "q {q}: m {m}");
            assert_eq!(t as u128, tri128(m128), "q {q}");
        };
        let mut ms: Vec<u128> = (0..5000).collect();
        for c in [47_453_132u128, 47_453_133, 3_037_000_499, 3_037_000_500, 6_074_000_998, 6_074_000_999] {
            ms.extend(c - 3..=c);
        }
        let mut x = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..200_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ms.push((x % 6_074_000_999) as u128);
        }
        for m in ms {
            for q in [tri128(m), tri128(m) + 1, tri128(m) + 2, tri128(m + 1) - 1, tri128(m + 1)] {
                if q >= 1 && q <= u64::MAX as u128 {
                    check(q);
                }
            }
        }
        for q in [u64::MAX as u128, u64::MAX as u128 - 1, 1 << 63, (1 << 50) - 1, 1 << 50, 1 << 53] {
            check(q);
        }
    }

    // emit against the string built step by step, every run of 1 to 40
    // letters up to letter 20000, on seeds of 1 to 12 letters.
    #[test]
    fn emit_matches_the_built_string() {
        for l in 1..=12usize {
            let seed: Vec<u8> = (0..l).map(|i| b'a' + (i * 7 % 26) as u8).collect();
            let mut s = seed.clone();
            let mut n = 1;
            while s.len() < 20_040 && s.len() >= 2 * n - 1 {
                let block: Vec<u8> = s[n - 1..2 * n - 1].iter().rev().copied().collect();
                s.extend(block);
                n += 1;
            }
            let top = if l < 2 { 2 * l } else { 20_000 };
            for a in 1..=top {
                for len in [1, 2, 3, 7, 16, 40] {
                    if a + len - 1 > s.len().min(if l < 2 { 2 * l } else { usize::MAX }) {
                        continue;
                    }
                    let mut out = vec![0u8; len];
                    unsafe { emit(seed.as_ptr(), l as u64, a as u64, len as u64, out.as_mut_ptr(), 1) };
                    assert_eq!(out, &s[a - 1..a - 1 + len], "seed {l}, letters {a}..+{len}");
                }
            }
        }
    }
}
