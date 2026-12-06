#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_1"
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

// Position of each colour on the "roygbv" wheel, packed as 3-bit fields at
// bit (byte & 31): r at 18, o at 15, y at 25, g at 7, b at 2, v at 22.
// The fields don't overlap, so `rank` is one shift and one mask (wasm's
// i32.shr_u already takes the shift amount mod 32).
const RANKS: u32 = 0 << 18 | 1 << 15 | 2 << 25 | 3 << 7 | 4 << 2 | 5 << 22;

fn rank(b: u8) -> u64 {
    (RANKS.wrapping_shr(b as u32) & 7) as u64
}

// Each step goes forward to the next colour, a full lap if already there,
// so the steps telescope: the total is the last position (counted from
// r at 0) plus 6 for every step whose colour is not after the previous
// one on the wheel. `last` is the program's last colour (r if it is empty)
// and `ups` the number of its `len` steps that did go to a later colour.
fn total(last: u8, len: u64, ups: u64) -> u64 {
    rank(last) + 6 * (len - ups)
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let (mut last, mut len, mut ups) = (b'r', 0, 0);
    // The program is the first line: it stops at its '\n' (or the '\r' of a
    // "\r\n"); both sort below every colour letter.
    for &b in aoc::input().iter().take_while(|&&b| b >= b'a') {
        ups += (rank(b) > rank(last)) as u64;
        len += 1;
        last = b;
    }
    aoc::answer(total(last, len, ups));
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::total;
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
        out: [u8; 23],
        // The colour before buf[0], right before it in memory, so the scan
        // can load every byte's predecessor from one address down.
        prev: u8,
        buf: [u8; BUF],
    }
    const _: () = assert!(size_of::<State>() == 4096);
    const _: () = assert!(core::mem::offset_of!(State, prev) + 1 == core::mem::offset_of!(State, buf));
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 23], prev: 0, buf: [0; BUF] };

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

    // Wheel positions of sixteen colours. (b + 1) / 2 has a different low
    // nibble for each colour (r 9, o 8, y 13, g 4, b 1, v 11): that nibble
    // picks the position from a 16-entry table.
    #[inline(always)]
    fn ranks(v: v128) -> v128 {
        let table = u8x16(0, 4, 0, 0, 3, 0, 0, 0, 1, 0, 0, 5, 0, 2, 0, 0);
        u8x16_swizzle(table, v128_and(u8x16_avgr(v, u8x16_splat(0)), u8x16_splat(15)))
    }

    // simd128 is on for the whole run, so everything inlines here and stays
    // in registers: a call into a function built with other features would
    // pass state through the shadow stack, a second page of memory.
    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let prev = unsafe { &raw mut ST.prev };
        // SAFETY (every load): i <= n <= CHUNK, so buf[i + k..][..16] is
        // inside ST.buf for k <= 48.
        let load = |i: usize| unsafe { v128_load(buf.add(i).cast()) };
        // The positions of the sixteen colours before the block at i.
        // SAFETY: as for load, one byte down; buf[-1] is ST.prev.
        let before = |i: usize| ranks(unsafe { v128_load(prev.add(i).cast()) });
        // Signed: bytes from 128 up end the line as well.
        let ends = |v: v128| i8x16_lt(v, i8x16_splat(b'a' as i8));
        // The wheel starts at r.
        // SAFETY: prev is only used here, through raw pointers.
        unsafe { prev.write(b'r') };
        let mut ups = u32x4_splat(0);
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
            // at or before n; bytes past it are never counted. `u` counts
            // down per lane, by one where a colour is after the one before
            // it on the wheel: at most CHUNK / 16 + 1 times each.
            const _: () = assert!(CHUNK / 16 + 1 <= 255);
            let mut u = u8x16_splat(0);
            let mut i = 0;
            loop {
                let (a, b, c, d) = (load(i), load(i + 16), load(i + 32), load(i + 48));
                if v128_any_true(ends(i8x16_min(i8x16_min(a, b), i8x16_min(c, d)))) {
                    break;
                }
                let (a, b, c, d) = (ranks(a), ranks(b), ranks(c), ranks(d));
                // The positions before a block's, from the block before it:
                // its last lane, then the block's own first fifteen (one
                // palignr on x86, where a second load and lookup is five).
                let shift = |p: v128, r: v128| {
                    i8x16_shuffle::<15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30>(p, r)
                };
                let (ua, ub) = (i8x16_gt(a, before(i)), i8x16_gt(b, shift(a, b)));
                let (uc, ud) = (i8x16_gt(c, shift(b, c)), i8x16_gt(d, shift(c, d)));
                u = i8x16_add(u, i8x16_add(i8x16_add(ua, ub), i8x16_add(uc, ud)));
                i += 64;
            }
            // The block where the line or the chunk ends: only the lanes
            // before the end count.
            let v = loop {
                let v = load(i);
                if v128_any_true(ends(v)) {
                    break v;
                }
                u = i8x16_add(u, i8x16_gt(ranks(v), before(i)));
                i += 16;
            };
            let k = i8x16_bitmask(ends(v)).trailing_zeros();
            let counted = i8x16_gt(i8x16_splat(k as i8), i8x16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15));
            u = i8x16_add(u, v128_and(i8x16_gt(ranks(v), before(i)), counted));
            ups = u32x4_add(ups, u32x4_extadd_pairwise_u16x8(u16x8_extadd_pairwise_u8x16(i8x16_neg(u))));
            i += k as usize;
            len += i as u64;
            done = i != n;
            // The next chunk follows this one's last colour.
            // SAFETY: prev[i] is buf[i - 1], or prev itself.
            unsafe { prev.write(*prev.add(i)) };
        }
        // Each u32 lane is under 2^30 (memory is 4 GiB at most), so the two
        // halves add without carrying into each other.
        let ups = u64x2_extract_lane::<0>(ups) + u64x2_extract_lane::<1>(ups);
        // SAFETY: prev was written above.
        answer(total(unsafe { *prev }, len, (ups >> 32) + (ups as u32) as u64));
    }
}
