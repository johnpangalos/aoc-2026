#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_2"
edition = "2024"
[profile.release]
opt-level = "z"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// whole run touches one 4 KiB page of memory.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The reference visits the colours in "rvbgyo" order (wheel positions 0, 5,
// 4, 3, 2, 1) starting at r, each colour costing one step per occurrence
// plus a forward walk from the previous colour. Each visited colour's first
// walk is 6 minus how far back the wheel it moved, and those backward moves
// add up to k, the "rvbgyo" index of the last colour present. So the total
// is 6 * len - k, for a program (the first line) of len colours.
const ORDER: [u8; 6] = *b"rvbgyo";

// `seen` has bit i set if ORDER[i] is in the program.
fn total(len: u64, seen: u32) -> u64 {
    6 * len - (seen | 1).ilog2() as u64
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let mut seen = 0;
    let mut len = 0;
    for &b in aoc::input() {
        if b == b'\n' || b == b'\r' {
            break;
        }
        let i = ORDER.iter().position(|&c| c == b);
        seen |= 1 << i.expect("the program has a byte that is not a colour");
        len += 1;
    }
    aoc::answer(total(len, seen));
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{ORDER, total};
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

    // The rest of State's page.
    const BUF: usize = 4096 - 36;
    // Bytes per read. The scan puts a '\n' after them and loads 16-byte
    // blocks four at a time from anywhere up to it: 64 spare bytes keep
    // those loads inside buf.
    const CHUNK: usize = BUF - 64;

    // All mutable state, exactly one 4 KiB page (aligned to one, so it never
    // straddles two): on the board's runner each fresh page touched costs
    // more than the whole scan. Nothing uses the shadow stack.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        buf: [u8; BUF],
    }
    const _: () = assert!(size_of::<State>() == 4096);
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24], buf: [0; BUF] };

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

    #[inline(always)]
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

    // (b + 1) / 2 has a different low nibble for each colour (r 9, o 8,
    // y 13, g 4, b 1, v 11): a 16-entry table indexed by it.
    const fn table(f: [u8; 6]) -> v128 {
        let mut t = [0; 16];
        let mut i = 0;
        while i < 6 {
            t[(ORDER[i] as usize + 1) / 2 % 16] = f[i];
            i += 1;
        }
        u8x16(t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11], t[12], t[13], t[14], t[15])
    }
    // The colour with that nibble (0 where there is none), and its `seen` bit.
    const COLOUR: v128 = table(ORDER);
    const BIT: v128 = table([1, 2, 4, 8, 16, 32]);

    // Per lane: the `seen` bit of the byte in v, and nonzero if it is not a
    // colour.
    #[inline(always)]
    fn classify(v: v128) -> (v128, v128) {
        let nibble = v128_and(u8x16_avgr(v, u8x16_splat(0)), u8x16_splat(15));
        (u8x16_swizzle(BIT, nibble), v128_xor(u8x16_swizzle(COLOUR, nibble), v))
    }

    // simd128 is on for the whole run, so everything inlines here and stays
    // in registers: a call into a function built with other features would
    // pass state through the shadow stack, a second page of memory.
    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        // SAFETY (every load): i <= n <= CHUNK, so buf[i + k..][..16] is
        // inside ST.buf for k <= 48.
        let load = |i: usize| unsafe { v128_load(buf.add(i).cast()) };
        // Signed: bytes from 128 up end the line as well (and then trap).
        let ends = |v: v128| i8x16_lt(v, i8x16_splat(b'a' as i8));
        let mut seen = u8x16_splat(0);
        let mut bad = u8x16_splat(0);
        let mut len = 0u64;
        // The program is the first line; the rest is read and ignored.
        let mut done = false;
        loop {
            let n = syscall(fd_read, 0, buf, CHUNK);
            if n > CHUNK {
                unreachable();
            }
            if n == 0 {
                break;
            }
            if done {
                continue;
            }
            // SAFETY: n <= CHUNK < BUF. The slice from the read is gone.
            unsafe { buf.add(n).write(b'\n') };
            // Whole blocks of colours, 64 bytes at a time (Cranelift checks
            // for an interrupt on every iteration). The '\n' at n stops this
            // at or before n; bytes past it are never counted.
            let mut i = 0;
            loop {
                let (a, b, c, d) = (load(i), load(i + 16), load(i + 32), load(i + 48));
                if v128_any_true(ends(i8x16_min(i8x16_min(a, b), i8x16_min(c, d)))) {
                    break;
                }
                let (a, b, c, d) = (classify(a), classify(b), classify(c), classify(d));
                seen = v128_or(v128_or(seen, v128_or(a.0, b.0)), v128_or(c.0, d.0));
                bad = v128_or(v128_or(bad, v128_or(a.1, b.1)), v128_or(c.1, d.1));
                i += 64;
            }
            // The block where the line or the chunk ends: only the lanes
            // before the end count.
            let v = loop {
                let v = load(i);
                if v128_any_true(ends(v)) {
                    break v;
                }
                let c = classify(v);
                seen = v128_or(seen, c.0);
                bad = v128_or(bad, c.1);
                i += 16;
            };
            let k = i8x16_bitmask(ends(v)).trailing_zeros();
            let counted = i8x16_gt(i8x16_splat(k as i8), i8x16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15));
            let c = classify(v);
            seen = v128_or(seen, v128_and(c.0, counted));
            bad = v128_or(bad, v128_and(c.1, counted));
            i += k as usize;
            len += i as u64;
            if i != n {
                // SAFETY: i < n.
                let end = unsafe { *buf.add(i) };
                if end != b'\n' && end != b'\r' {
                    unreachable();
                }
                done = true;
            }
        }
        if v128_any_true(bad) {
            unreachable();
        }
        // Fold the sixteen lanes of `seen` into one byte.
        let s = u64x2_extract_lane::<0>(seen) | u64x2_extract_lane::<1>(seen);
        let s = s | s >> 32;
        let s = s | s >> 16;
        answer(total(len, (s | s >> 8) as u32 & 63));
    }
}
