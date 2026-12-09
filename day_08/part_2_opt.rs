#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_08_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std input; on wasm it has its own I/O, below,
// so a run touches one 4 KiB page: input, output and the iovec together.
#[cfg(not(target_os = "wasi"))]
#[allow(dead_code, unused_imports)]
#[path = "../aoc.rs"]
mod aoc;

// No string building: each run of password letters is traced back to the
// seed. With a seed of L letters, step N appends letters L + T(N-1) + 1 ..=
// L + T(N), T(n) = n(n+1)/2, and the kth of them is letter 2N - k (the
// block is letters N..=2N-1 reversed). So letters a..a+c of one step's
// block are letters 2N-k-c+1..=2N-k read backwards, and `emit` follows a
// whole run down at once, splitting it where it crosses a block edge: a
// handful of square roots per password, not one per letter and level.
//
// Part 2 (part_1_opt.rs but for SHIFT and MIN_START): the start moved on
// by 10^14.

const SHIFT: u64 = 100_000_000_000_000;
// Part 1 counts from letter 1; part 2's shift makes 0 a start too.
const MIN_START: u64 = 0;

#[cfg(target_arch = "wasm32")]
#[inline(always)]
fn bad() -> ! {
    core::arch::wasm32::unreachable()
}
#[cfg(not(target_arch = "wasm32"))]
#[inline(always)]
fn bad() -> ! {
    panic!("bad input")
}

// floor(sqrt(x)), x < 2^63, by Newton's method from a power of two at or
// above the root: integers only, exact.
#[inline(always)]
fn isqrt(x: u64) -> u64 {
    if x == 0 {
        return 0;
    }
    let mut s = 1u64 << (65 - x.leading_zeros()) / 2;
    loop {
        let t = (s + x / s) / 2;
        if t >= s {
            return s;
        }
        s = t;
    }
}

// The largest n whose T(n) = n(n+1)/2 fits in a u64.
const TRI_MAX: u64 = 6_074_000_999;

// T(n), n <= TRI_MAX. (No checked_mul: on wasm32 a u64 one is a call to
// __multi3, which returns through the shadow stack, a fresh page.)
#[inline(always)]
fn tri(n: u64) -> u64 {
    if n % 2 == 0 { n / 2 * (n + 1) } else { n * n.div_ceil(2) }
}

// For q >= 1, the least n with T(n) >= q, and T(n - 1).
//
// T(n-1) < q <= T(n) gives (n-1)^2 < 2q < (n+1)^2, so isqrt(2q) is n - 1
// or n. With m = isqrt(floor(q/2)) (q/2 fits where 2q may not),
// 4m^2 <= 2q < 4(m+1)^2 - 2, so isqrt(2q) is 2m or 2m + 1, and n is one of
// 2m, 2m + 1, 2m + 2.
#[inline(always)]
fn step(q: u64) -> (u64, u64) {
    let mut n = 2 * isqrt(q / 2);
    // A T(n) past u64 is past q too.
    while n <= TRI_MAX && tri(n) < q {
        n += 1;
    }
    // T(n - 1) < q, so n - 1 <= TRI_MAX.
    (n, tri(n - 1))
}

// Writes letters a, a+1, ..., a+m-1 (1-based) of the string grown from
// seed[..l] to dst, dst+dir, dst+2dir, ... (dir is 1 or -1). Traps if a
// step it needs would read past the string it extends.
//
// SAFETY: seed[..l] readable; dst + dir*i writable for i < m.
unsafe fn emit(seed: *const u8, l: u64, mut a: u64, mut m: u64, mut dst: *mut u8, dir: isize) {
    while m != 0 {
        let c;
        if a <= l {
            // In the seed: copy.
            c = m.min(l - a + 1);
            for i in 0..c as usize {
                unsafe { *dst.offset(dir * i as isize) = *seed.add(a as usize - 1 + i) };
            }
        } else {
            let q = a - l;
            let (n, t) = step(q);
            // Step n reads letters n..=2n-1: they must exist before it.
            if 2 * n - 1 > l + t {
                bad();
            }
            let k = q - t;
            c = m.min(n - k + 1);
            // Letters a..a+c are 2n-k down to 2n-k-c+1.
            unsafe { emit(seed, l, 2 * n - k - c + 1, c, dst.offset(dir * (c as isize - 1)), -dir) };
        }
        a = a.wrapping_add(c);
        m -= c;
        dst = dst.wrapping_offset(dir * c as isize);
    }
}

const fn ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r')
}

// The input's next line with something in it, trimmed of ASCII whitespace
// (blank lines skipped), as (start, end) offsets: None at the end.
#[inline(always)]
fn next_line(t: &[u8], i: &mut usize) -> Option<(usize, usize)> {
    loop {
        let mut s = *i;
        if s >= t.len() {
            return None;
        }
        let mut e = s;
        while e < t.len() && t[e] != b'\n' {
            e += 1;
        }
        *i = e + 1;
        while s < e && ws(t[s]) {
            s += 1;
        }
        while e > s && ws(t[e - 1]) {
            e -= 1;
        }
        if s < e {
            return Some((s, e));
        }
    }
}

// The next line, which must start with the `len` bytes packed little-endian
// into lo and hi (immediates, where a byte string would be a data segment):
// what follows them, trimmed.
#[inline(always)]
fn field(t: &[u8], i: &mut usize, lo: u64, hi: u64, len: usize) -> (usize, usize) {
    let Some((mut s, e)) = next_line(t, i) else { bad() };
    for k in 0..len {
        let c = if k < 8 { lo >> 8 * k } else { hi >> 8 * (k - 8) } as u8;
        if s == e || t[s] != c {
            bad();
        }
        s += 1;
    }
    while s < e && ws(t[s]) {
        s += 1;
    }
    (s, e)
}

// A u64 as Rust's parse reads it: an optional '+', then digits.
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
        let d = t[s].wrapping_sub(b'0');
        if d > 9 {
            bad();
        }
        // v * 10 + d <= u64::MAX = 18446744073709551615.
        if v > 1_844_674_407_370_955_161 || v == 1_844_674_407_370_955_161 && d > 5 {
            bad();
        }
        v = v * 10 + d as u64;
        s += 1;
    }
    v
}

const PASSWORD: u64 = u64::from_le_bytes(*b"Password");

// Parses the input; returns the seed's offset and length in it, the first
// letter's position and the password's length.
#[inline(always)]
fn parse(t: &[u8]) -> (usize, u64, u64, u64) {
    let mut i = 0;
    let (s, e) = field(t, &mut i, u64::from_le_bytes(*b"Seed:\0\0\0"), 0, 5);
    for &b in &t[s..e] {
        if !b.is_ascii_lowercase() {
            bad();
        }
    }
    let start = number(t, field(t, &mut i, PASSWORD, u64::from_le_bytes(*b" start:\0"), 15));
    let length = number(t, field(t, &mut i, PASSWORD, u64::from_le_bytes(*b" length:"), 16));
    if next_line(t, &mut i).is_some() || start < MIN_START {
        bad();
    }
    let Some(first) = start.checked_add(SHIFT) else { bad() };
    // The last letter's position must fit in a u64.
    if length != 0 && first.checked_add(length - 1).is_none() {
        bad();
    }
    (s, (e - s) as u64, first, length)
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let t = aoc::input();
    let (s, l, first, length) = parse(t);
    let mut out = vec![0u8; usize::try_from(length).unwrap()];
    unsafe { emit(t[s..].as_ptr(), l, first, length, out.as_mut_ptr(), 1) };
    out.push(b'\n');
    use std::io::Write;
    std::io::stdout().write_all(&out).unwrap();
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{bad, emit, parse};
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

    // The only static: the iovec and fd_read's count. It sits right after
    // the 16 KiB stack, at a 4 KiB boundary, and the input and then the
    // output follow it from __heap_base, so a normal run touches that one
    // page. Fresh memory is zero: no data segment.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
    }
    static mut ST: State = State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0 };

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
                bad();
            }
            *nio
        }
    }

    // Grows memory until its first `end` bytes exist.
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

    #[unsafe(no_mangle)]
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
            if got > room {
                bad();
            }
            if got == 0 {
                break;
            }
            len += got;
        }
        // SAFETY: mem[..len] was written by fd_read and isn't written again.
        let t = unsafe { core::slice::from_raw_parts(mem, len) };
        let (s, l, first, length) = parse(t);
        // The password and its newline go right after the input.
        let Some(n) = usize::try_from(length).ok().and_then(|n| n.checked_add(1)) else { bad() };
        let Some(end) = (base + len).checked_add(n) else { bad() };
        reach(end);
        // SAFETY: out[..n] is inside memory, past the input.
        let out = unsafe { mem.add(len) };
        unsafe {
            emit(mem.add(s), l, first, length, out, 1);
            out.add(n - 1).write(b'\n');
        }
        let mut p = out.cast_const();
        let mut left = n;
        while left != 0 {
            let w = syscall(fd_write, 1, p, left);
            if w == 0 || w > left {
                bad();
            }
            // SAFETY: w <= left.
            p = unsafe { p.add(w) };
            left -= w;
        }
    }
}
