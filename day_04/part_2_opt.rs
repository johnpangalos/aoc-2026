#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_04_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// input is read straight into the buffer the solve works on.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The shortest period of the barcode, '?' matching any colour: the smallest
// w such that, in every column i mod w, all the known bytes are the same.
// The reference compares bytes, so any byte other than '?' is a "colour".
//
// w is tested row by row (rows of w bytes): `ring` holds, per column, the
// last colour seen in it so far ('?' if none), and each row must agree with
// it wherever both have a colour. Row 1 is compared with row 0 in place, so
// a wrong w usually fails in its first block. On wasm a cheaper filter
// (in `period`) rules out almost every wrong w before that.

const Q: u8 = b'?';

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
    const LO: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    const HI: u64 = !LO;
    const QS: u64 = Q as u64 * 0x0101_0101_0101_0101;
    // High bit of each byte of v that is not zero.
    let nz = |v: u64| ((v & LO).wrapping_add(LO) | v) & HI;
    let (a, b) = unsafe { (prev.cast::<u64>().read_unaligned(), cur.cast::<u64>().read_unaligned()) };
    let known = nz(b ^ QS);
    let clash = nz(a ^ QS) & known & nz(a ^ b);
    let sel = (known >> 7) * 0xff;
    unsafe { out.cast::<u64>().write_unaligned(a ^ (a ^ b) & sel) };
    clash != 0
}

// Whether s[..n] has period w (0 < w < n). ring is scratch for w columns.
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

// The reference's answer for s[..n]: its shortest period, or usize::MAX
// (as a u64: the reference is built for 64 bits) for an empty barcode.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn period(s: *const u8, n: usize, ring: *mut u8) -> u64 {
    if n == 0 {
        return u64::MAX;
    }
    for w in 1..n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
    }
    n as u64
}

// Scratch for `period` on wasm: the first 16 colours of the barcode, each
// in all 16 lanes, and where they are.
#[cfg(target_arch = "wasm32")]
#[repr(C, align(16))]
struct Keys {
    colour: [[u8; 16]; 16],
    at: [usize; 16],
}

// As above, on wasm. Almost every w fails, so w are first filtered sixteen
// at a time: w fails if, for one of the first 16 colours (at p), the byte
// at p + w is another colour. For each colour that is one compare against
// the 16 bytes at p + w.., one lane per w. A wrong w passes with odds of
// about 0.72^16 (in a barcode like the real one), and those that pass get
// the full test.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable; keys not aliased.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
unsafe fn period(s: *const u8, n: usize, ring: *mut u8, keys: *mut Keys) -> u64 {
    use core::arch::wasm32::*;
    if n == 0 {
        return u64::MAX;
    }
    // SAFETY: keys is the caller's; s[..n] readable.
    let keys = unsafe { &mut *keys };
    let mut k = 0;
    let mut i = 0;
    while k < 16 && i < n {
        let b = unsafe { *s.add(i) };
        if b != Q {
            keys.colour[k] = [b; 16];
            keys.at[k] = i;
            k += 1;
        }
        i += 1;
    }
    if k == 0 {
        // No colour at all: anything fits.
        return 1;
    }
    // Fewer than 16 colours: repeat the last (the filter only gets weaker).
    for j in k..16 {
        keys.colour[j] = keys.colour[k - 1];
        keys.at[j] = keys.at[k - 1];
    }
    let last = keys.at[15];
    let q = u8x16_splat(Q);
    let mut w = 1;
    // Every lane in range: p + w + 15 < n for every p <= last.
    while w + 16 + last <= n {
        let mut clash = u8x16_splat(0);
        for j in 0..16 {
            // SAFETY: at[j] + w + 16 <= n; colour[j] is 16 bytes.
            let (v, c) = unsafe {
                (v128_load(s.add(keys.at[j] + w).cast()), v128_load(keys.colour[j].as_ptr().cast()))
            };
            clash = v128_or(clash, v128_and(u8x16_ne(v, c), u8x16_ne(v, q)));
        }
        let mut pass = u8x16_bitmask(u8x16_eq(clash, u8x16_splat(0)));
        while pass != 0 {
            let t = w + pass.trailing_zeros() as usize;
            pass &= pass - 1;
            // SAFETY: t < w + 16 <= n.
            if unsafe { fits(s, n, t, ring) } {
                return t as u64;
            }
        }
        w += 16;
    }
    while w < n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
        w += 1;
    }
    n as u64
}

// A block's newlines as a bit mask: bit i * NL_BIT for byte i.
#[cfg(target_arch = "wasm32")]
const NL_BIT: u32 = 1;
#[cfg(not(target_arch = "wasm32"))]
const NL_BIT: u32 = 8;

// The '\n' among the B bytes at p (NL_BIT apart in the result).
//
// SAFETY: B bytes readable at p.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn newlines(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let v = unsafe { v128_load(p.cast()) };
    u8x16_bitmask(u8x16_eq(v, u8x16_splat(b'\n'))) as u64
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn newlines(p: *const u8) -> u64 {
    const LO: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    let t = unsafe { p.cast::<u64>().read_unaligned() } ^ 0x0a0a_0a0a_0a0a_0a0a;
    // High bit of each zero byte of t, exactly.
    !(((t & LO) + LO) | t) & !LO
}

// Copies the B bytes at p to d.
//
// SAFETY: B bytes readable at p and writable at d.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn copy(p: *const u8, d: *mut u8) {
    use core::arch::wasm32::*;
    unsafe { v128_store(d.cast(), v128_load(p.cast())) };
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn copy(p: *const u8, d: *mut u8) {
    unsafe { d.cast::<u64>().write_unaligned(p.cast::<u64>().read_unaligned()) };
}

// Joins the lines as str::lines does: drops every '\n' and a '\r' right
// before one. Lines may be split anywhere between reads.
struct Strip {
    // Bytes kept so far, and whether the last byte seen was '\r'.
    len: usize,
    cr: bool,
}

impl Strip {
    // Appends the n bytes just read to buf[len + B..] to the kept bytes at
    // buf[len..]. The input goes by in blocks of B bytes, a fixed stride, so
    // no load waits on the one before. Each copy stores B bytes but never
    // past the next byte still to copy: the gap between the two starts at
    // B and only grows.
    //
    // SAFETY: buf[len..len + n + 3B] readable and writable.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    #[inline]
    unsafe fn feed(&mut self, buf: *mut u8, n: usize) {
        let src = unsafe { buf.add(self.len + B) };
        let mut dst = unsafe { buf.add(self.len) };
        // Bytes before src + c are copied (stores may have overwritten
        // them since: read only from c on); cr: src[c - 1] was '\r'.
        let mut cr = self.cr;
        let mut c = 0;
        let mut pos = 0;
        while pos < n {
            // SAFETY (the whole loop): pos < n, pos <= c <= pos + B, so
            // every read is within 2B of src + pos; dst + B <= src + c.
            let mut m = unsafe { newlines(src.add(pos)) };
            let end = n.min(pos + B);
            if end - pos < B {
                m &= (1 << ((end - pos) as u32 * NL_BIT)) - 1;
            }
            while m != 0 {
                let j = pos + (m.trailing_zeros() / NL_BIT) as usize;
                m &= m - 1;
                // Keep src[c..j] (under B bytes: c > j - B), less a '\r'
                // right before the '\n' (kept earlier, maybe in an
                // earlier read).
                unsafe {
                    if j > c {
                        cr = *src.add(j - 1) == b'\r';
                    }
                    copy(src.add(c), dst);
                    dst = dst.add(j - c).sub(cr as usize);
                }
                cr = false;
                c = j + 1;
            }
            // The rest of the block (c may already be one past it).
            if c < end {
                unsafe {
                    cr = *src.add(end - 1) == b'\r';
                    copy(src.add(c), dst);
                    dst = dst.add(end - c);
                }
                c = end;
            }
            pos += B;
        }
        self.len = unsafe { dst.offset_from(buf) } as usize;
        self.cr = cr;
    }
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    let mut buf = vec![0u8; 2 * input.len() + 6 * B];
    let mut st = Strip { len: 0, cr: false };
    // In uneven pieces, like reads, so '\r' and '\n' get split up too.
    for chunk in input.chunks(1001) {
        buf[st.len + B..st.len + B + chunk.len()].copy_from_slice(chunk);
        unsafe { st.feed(buf.as_mut_ptr(), chunk.len()) };
    }
    let n = st.len;
    let (s, ring) = buf.split_at_mut(n);
    aoc::answer(unsafe { period(s.as_ptr(), n, ring.as_mut_ptr()) });
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{B, Keys, Strip, period};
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

    // The board caps input at 1 MiB; anything longer traps.
    const CAP: usize = 1 << 20;

    // All mutable state in one static, page-aligned, the I/O fields right
    // before the input: the barcode (at most CAP bytes), then the ring
    // (at most as long). Fresh memory is zero: no data segment.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        keys: Keys,
        buf: [u8; 2 * CAP + 6 * B],
    }
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        out: [0; 24],
        keys: Keys { colour: [[0; 16]; 16], at: [0; 16] },
        buf: [0; 2 * CAP + 6 * B],
    };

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
        let mut st = Strip { len: 0, cr: false };
        let mut total = 0;
        // Each read lands B bytes past what is kept so far (Strip::feed),
        // so the barcode ends up at buf[..len].
        loop {
            // SAFETY: len <= total <= CAP, and the read (CAP + 1 - total
            // bytes) and feed's B bytes past it fit.
            let n = syscall(fd_read, 0, unsafe { buf.add(st.len + B) }, CAP + 1 - total);
            if n == 0 {
                break;
            }
            total += n;
            if total > CAP {
                unreachable();
            }
            // SAFETY: fd_read just wrote buf[len..len + n].
            unsafe { st.feed(buf, n) };
        }
        let n = st.len;
        // SAFETY: the ring starts past the barcode, rounded up, and its
        // n + B bytes fit: n + 2B + n + B <= 2 CAP + 4B.
        let ring = unsafe { buf.add((n + B) & !(B - 1)) };
        answer(unsafe { period(buf, n, ring, &raw mut ST.keys) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(input: &[u8]) -> u64 {
        let s: Vec<u8> = input.split(|&b| b == b'\n').flat_map(|l| l.strip_suffix(b"\r").unwrap_or(l)).copied().collect();
        let mut ring = vec![0; s.len() + B];
        unsafe { period(s.as_ptr(), s.len(), ring.as_mut_ptr()) }
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_bytes!("example-2.txt")), 16);
    }
}
