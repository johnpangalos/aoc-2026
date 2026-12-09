#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Every value the screen can show is 0..=9999, so the search is a flood fill
// over 10,000 states. A press that would show more than four digits does
// nothing, so it can never lead anywhere new: such presses are written as
// a hit on 0, which is seen from the start.
//
// The fill: `HITS` has a byte per value, set (0x80) whenever any press
// lands there, by plain stores (no read, no branch). A scan turns 64 bytes
// at a time into a bit mask, and the bits it hasn't seen before (`SEEN`)
// are new values: summed, and gathered (ascending) into a small buffer,
// which, when full or at the end of the scan, gets every button pressed on
// it. Scans repeat until one finds nothing new. A value can be found in the
// same scan that pressed into it (if it lies ahead) or in the next.
//
// The buffer is sorted, so a button that only works below a limit (a
// multiply, an append, oct) is pressed on a prefix of it and needs no
// check. Everything (I/O state, seen bits, buffer, hits) sits in one static
// of three 4 KiB pages, and a short input lands in the third.

const APPEND: u32 = 0;
const MUL: u32 = 1;
const DIV: u32 = 2;
const OCT: u32 = 3;
// A replace of one digit by another.
const REP1: u32 = 4;
// Any other replace, done the long way.
const REPL: u32 = 5;

// A button: it acts on values up to `lim`. Append: x = A, y = 10^len(A).
// Multiply: x = A. Divide: x = ceil-ish 2^32 / A (see `div_magic`). Oct:
// nothing. One-digit replace: x = A's digit, y = B's. Other replace: A at
// inp[x..x + y], B at inp[z..z + w].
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

// Values seen are found in 64-byte blocks: 157 of them cover 0..10048.
const BLOCKS: usize = 157;
// The press buffer's size.
const CAP: usize = 256;

#[repr(C)]
struct Mem {
    // wasm I/O state (unused natively).
    iov: [usize; 2],
    nio: usize,
    out: [u8; 12],
    // Bit k of seen[b]: value 64b + k was found.
    seen: [u64; BLOCKS],
    buf: [u16; CAP],
    // hits[v] = 0x80 once a press has reached v.
    hits: [u8; BLOCKS * 64],
}

static mut M: Mem = Mem { iov: [0; 2], nio: 0, out: [0; 12], seen: [0; BLOCKS], buf: [0; CAP], hits: [0; BLOCKS * 64] };

// floor(v / A) = (v * m) >> 32 for every v <= 9999 with m = floor(2^32 / A)
// + 1, 2 <= A: the error v * (m - 2^32 / A) / 2^32 < 2^-18 stays below the
// distance 1 / A from v / A up to the next integer.
fn div_magic(a: u32) -> u32 {
    ((1u64 << 32) / a as u64 + 1) as u32
}

// A number as `str::parse::<u128>` reads it (an optional '+', then at
// least one digit and nothing else, no overflow), clamped to 10000; None if
// it doesn't parse.
// SAFETY: p[..n] is readable.
unsafe fn num(p: *const u8, n: usize) -> Option<u32> {
    let mut i = 0;
    if n > 0 && unsafe { *p } == b'+' {
        i = 1;
    }
    if i == n {
        return None;
    }
    let mut v: u128 = 0;
    while i < n {
        let d = unsafe { *p.add(i) }.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        v = v.checked_mul(10)?.checked_add(d as u128)?;
        i += 1;
    }
    Some(if v > 10000 { 10000 } else { v as u32 })
}

// The button in inp[s..e] (a whitespace-free token), as the reference reads
// it: leading '[' and trailing ']' trimmed, then "oct", "bksp", "*A", "/A",
// "A->B" (at the first "->") or "A". Some(None) for a button that can never
// reach a new value; None if the reference panics on it (it doesn't parse,
// or divides by 0, which happens at the first press, on 0). `plus` is set
// for an append of "+A", which the reference can press only on 0.
// SAFETY: inp[s..e + 4] is readable.
unsafe fn button(inp: *const u8, mut s: usize, mut e: usize, plus: &mut bool) -> Option<Option<Btn>> {
    let at = |i: usize| unsafe { *inp.add(i) };
    while s < e && at(s) == b'[' {
        s += 1;
    }
    while e > s && at(e - 1) == b']' {
        e -= 1;
    }
    let w = e - s;
    let mut b = Btn { kind: OCT, lim: 4095, x: 0, y: 0, z: 0, w: 0 };
    if w == 3 && at(s) == b'o' && at(s + 1) == b'c' && at(s + 2) == b't' {
        return Some(Some(b));
    }
    if w == 4 && at(s) == b'b' && at(s + 1) == b'k' && at(s + 2) == b's' && at(s + 3) == b'p' {
        b.kind = DIV;
        b.lim = 9999;
        b.x = div_magic(10);
        return Some(Some(b));
    }
    if w > 0 && (at(s) == b'*' || at(s) == b'/') {
        let a = unsafe { num(inp.add(s + 1), w - 1) }?;
        if at(s) == b'*' {
            // *0 and *1 lead only to values already seen, *10000 nowhere.
            if a < 2 || a > 9999 {
                return Some(None);
            }
            b.kind = MUL;
            b.lim = 9999 / a;
            b.x = a;
        } else {
            if a == 0 {
                return None;
            }
            // /1 leads nowhere new, nor does anything to 0.
            if a < 2 || a > 9999 {
                return Some(None);
            }
            b.kind = DIV;
            b.lim = 9999;
            b.x = div_magic(a);
        }
        return Some(Some(b));
    }
    let mut j = s;
    while j + 1 < e && !(at(j) == b'-' && at(j + 1) == b'>') {
        j += 1;
    }
    if j + 1 < e {
        let (an, c, cn) = (j - s, j + 2, e - j - 2);
        // A that isn't all digits, or is longer than a display, never
        // matches; nor does A -> A change anything.
        if an > 4 || (0..an).any(|k| !at(s + k).is_ascii_digit()) {
            return Some(None);
        }
        if an == cn && (0..an).all(|k| at(s + k) == at(c + k)) {
            return Some(None);
        }
        b.lim = 9999;
        if an == 1 && cn == 1 && at(c).is_ascii_digit() {
            b.kind = REP1;
            b.x = (at(s) - b'0') as u32;
            b.y = (at(c) - b'0') as u32;
        } else {
            b.kind = REPL;
            b.x = s as u32;
            b.y = an as u32;
            b.z = c as u32;
            b.w = cn as u32;
        }
        return Some(Some(b));
    }
    let a = unsafe { num(inp.add(s), w) }?;
    if a > 9999 {
        return Some(None);
    }
    b.kind = APPEND;
    b.x = a;
    if at(s) == b'+' {
        // "v+A" is no number: the reference panics on any v but 0.
        *plus = true;
        b.lim = 0;
    } else if w <= 3 {
        b.y = [1, 10, 100, 1000][w];
        b.lim = (9999 - a) / b.y;
    } else {
        b.lim = 0;
    }
    Some(Some(b))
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

// Bit k set if p[k] has its top bit, for 64 bytes.
#[cfg(not(target_os = "wasi"))]
fn top_mask(p: *const u8) -> u64 {
    let mut m = 0;
    for k in 0..64 {
        m |= ((unsafe { *p.add(k) } >> 7) as u64) << k;
    }
    m
}

#[cfg(target_os = "wasi")]
#[inline]
#[target_feature(enable = "simd128")]
fn top_mask(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let mut m = 0;
    for k in 0..4 {
        // SAFETY: the caller has 64 readable bytes at p.
        m |= (u8x16_bitmask(unsafe { v128_load(p.add(16 * k).cast()) }) as u64) << (16 * k);
    }
    m
}

// The buttons, read in one pass: whitespace masks 64 bytes at a time, then
// a button per token. Writes the ones that can reach something at `bs`;
// returns how many, or None if one doesn't parse.
// SAFETY: inp[..len + 64] is readable; bs has room for (len + 1) / 2.
#[cfg_attr(target_os = "wasi", target_feature(enable = "simd128"))]
unsafe fn buttons(inp: *const u8, len: usize, bs: *mut Btn, plus: &mut bool) -> Option<usize> {
    let mut n = 0;
    let mut open = false;
    let mut tok = 0;
    let mut base = 0;
    loop {
        let (ws, end) = if base < len {
            // Bytes past the end count as whitespace.
            let past = if len - base >= 64 { 0 } else { !0u64 << (len - base) };
            #[allow(unused_unsafe)]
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
                if let Some(b) = unsafe { button(inp, tok, base + k as usize, plus) }? {
                    unsafe { bs.add(n).write(b) };
                    n += 1;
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

// v's decimal digits as bytes, units in the low byte, and a mask of the
// bytes that are digits (v < 10^4; 0 has one digit).
#[inline(always)]
fn bcd(v: u32) -> (u32, u32) {
    let hi = (v * 5243) >> 19;
    let x = (v - hi * 100) | hi << 16;
    let t = ((x * 103) >> 10) & 0x000F_000F;
    let z = (x - t * 10) | t << 8;
    let nd = 1 + (v >= 10) as u32 + (v >= 100) as u32 + (v >= 1000) as u32;
    (z, u32::MAX >> (32 - 8 * nd))
}

// Four digit bytes back to a number.
#[inline(always)]
fn from_bcd(z: u32) -> u32 {
    let p = (z & 0x00FF_00FF) + ((z >> 8) & 0x00FF_00FF) * 10;
    (p & 0xFFFF) + (p >> 16) * 100
}

// The general replace on v: the screen after it (0 for "does nothing"), or
// None where the reference panics (no number).
// SAFETY: inp[a..a + an] and inp[c..c + cn] are readable.
unsafe fn replace(v: u32, inp: *const u8, a: usize, an: usize, c: usize, cn: usize) -> Option<u32> {
    let (z, mask) = bcd(v);
    let sn = (mask.count_ones() / 8) as usize;
    let mut s = [0u8; 4];
    for i in 0..sn {
        s[i] = b'0' + (z >> (8 * (sn - 1 - i))) as u8;
    }
    // The result fed a byte at a time: (bytes, digits, significant digits,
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
        feed_c(&mut feed)?;
        for i in 0..sn {
            feed(s[i])?;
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

// Presses every button on buf[..n] (ascending), marking where they land.
// None if a press panics in the reference.
// SAFETY: as in `solve`.
#[inline(never)]
unsafe fn press_all(inp: *const u8, bs: *const Btn, nb: usize, n: usize) -> Option<()> {
    unsafe {
        let buf = (&raw const M.buf).cast::<u16>();
        let hits = (&raw mut M.hits).cast::<u8>();
        for i in 0..nb {
            let b = *bs.add(i);
            // How many values are within the button's limit.
            let mut cnt = n;
            if b.lim < 9999 {
                let (mut lo, mut hi) = (0, n);
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    if (*buf.add(mid) as u32) <= b.lim {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                cnt = lo;
            }
            match b.kind {
                APPEND => {
                    for j in 0..cnt {
                        *hits.add((*buf.add(j) as u32 * b.y + b.x) as usize) = 0x80;
                    }
                }
                MUL => {
                    for j in 0..cnt {
                        *hits.add((*buf.add(j) as u32 * b.x) as usize) = 0x80;
                    }
                }
                DIV => {
                    for j in 0..cnt {
                        *hits.add(((*buf.add(j) as u64 * b.x as u64) >> 32) as usize) = 0x80;
                    }
                }
                OCT => {
                    for j in 0..cnt {
                        let v = *buf.add(j) as u32;
                        let w = v + 2 * ((v >> 3) & 7) + 36 * ((v >> 6) & 7) + 488 * (v >> 9);
                        *hits.add(w as usize) = 0x80;
                    }
                }
                REP1 => {
                    let a4 = b.x * 0x0101_0101;
                    let ab = b.x ^ b.y;
                    for j in 0..cnt {
                        let (z, digits) = bcd(*buf.add(j) as u32);
                        // Bytes equal to A: z ^ a4 has a zero byte there,
                        // and none above 0x0F, so adding 0x7F sets a byte's
                        // top bit unless it was zero.
                        let m = !(z ^ a4).wrapping_add(0x7F7F_7F7F) & 0x8080_8080 & digits;
                        *hits.add(from_bcd(z ^ (m >> 7) * ab) as usize) = 0x80;
                    }
                }
                _ => {
                    for j in 0..cnt {
                        let w = replace(*buf.add(j) as u32, inp, b.x as usize, b.y as usize, b.z as usize, b.w as usize)?;
                        *hits.add(w as usize) = 0x80;
                    }
                }
            }
        }
        Some(())
    }
}

// The sum of every value reachable, or None if the reference panics.
// SAFETY: inp[..len + 64] is readable; M is all zero.
#[cfg_attr(target_os = "wasi", target_feature(enable = "simd128"))]
unsafe fn solve(inp: *const u8, len: usize) -> Option<u32> {
    unsafe {
        let bs = reserve((len + 1) / 2 * size_of::<Btn>()).cast::<Btn>();
        let mut plus = false;
        let nb = buttons(inp, len, bs, &mut plus)?;
        alloc(nb * size_of::<Btn>());

        let seen = (&raw mut M.seen).cast::<u64>();
        let buf = (&raw mut M.buf).cast::<u16>();
        let hits = (&raw mut M.hits).cast::<u8>();
        *hits = 0x80;
        let mut sum = 0u32;
        loop {
            let mut found = false;
            let mut n = 0;
            for blk in 0..BLOCKS {
                #[allow(unused_unsafe)]
                let hm = unsafe { top_mask(hits.add(64 * blk)) };
                let mut new = hm & !*seen.add(blk);
                if new == 0 {
                    continue;
                }
                *seen.add(blk) = hm;
                found = true;
                while new != 0 {
                    let v = 64 * blk as u32 + new.trailing_zeros();
                    new &= new - 1;
                    sum += v;
                    *buf.add(n) = v as u16;
                    n += 1;
                    if n == CAP {
                        press_all(inp, bs, nb, n)?;
                        n = 0;
                    }
                }
            }
            if n > 0 {
                press_all(inp, bs, nb, n)?;
            }
            if !found {
                break;
            }
        }
        if plus && sum > 0 {
            return None;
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

    // simd128 is on here so the masks inline.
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
