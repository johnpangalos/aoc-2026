#!/usr/bin/env -S cargo -Zscript
---cargo
cargo-features = ["profile-rustflags"]
[package]
name = "day_03_part_2"
edition = "2024"
[package.metadata.wasm]
stack-size = 32768
[profile.release]
opt-level = 3
rustflags = ["-C", "llvm-args=-disable-lsr"]
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

use core::mem::MaybeUninit;

// Every square (any orientation) is counted once, from its first corner A
// in reading order (top row, then leftmost). Its two sides from A both go
// to later corners, so one is v = (a, b) with a >= 1, b >= 0 and the other
// is v turned a quarter, (-b, a): the corners are
//   A, B = A + (a, b), D = A + (-b, a), C = A + (a - b, a + b).
// The other choice of v, (b, -a), goes up, so the pair (A, v) is unique.
// All four are in the grid exactly when b <= x, a <= w - 1 - x and
// a + b <= h - 1 - y (A = (x, y)). The reference finds the same squares
// from every pair of '#' and drops duplicates.
//
// For one A and one b, as a goes 1, 2, ..., B walks right along a row, D
// down a column and C down a diagonal; for one A and one a, as b goes 0,
// 1, ..., B walks down a column, D left along a row and C down an
// anti-diagonal. So the grid is kept as bits five times (by rows, by rows
// read right to left, by columns, by diagonals and by anti-diagonals),
// and the count for (A, b) or (A, a) is the popcount of the AND of three
// bit strings, one to three 64-bit words of them. Each A walks whichever
// of a and b has fewer values: b for A in the left half, a in the right.
//
// The grids are laid out for that walk's inner loop (`strips`), which is
// nearly all of the run time:
// - A cell's bit in its diagonal is numbered by (x + y) / 2, and in its
//   anti-diagonal by (y - x + w) / 2. C's number is then the same for
//   every b (or every a) of one A, as B's and D's are: all the strings of
//   one A start at the same bit of their rows, columns and diagonals. So
//   the three shifts never change during a walk.
// - Every row, column and diagonal takes RUN bytes whatever the grid's
//   size, and each step of a walk is the next run up in its row and
//   column grids and the next but one in its diagonal grid (C's diagonal
//   moves by two): rows are kept bottom row first and b walks down from
//   its biggest value. So the strings of one walk are at fixed offsets
//   known at compile time, and `strips` is the same code for both halves.
// - Each A's walk is one call of `strips`, with as many steps as its
//   longest string has places and as many words a step as its longest
//   string needs: shorter strings end in zeros (see `solve`), and the
//   extra work costs less than the branches that would skip it.
// The As are taken a column at a time: down a column the walks are the
// same number of steps (until the bottom cuts them short), so the
// branches of `strips` are predictable.

// Bytes per row, column or (anti-)diagonal in the bit grids, and bits.
const RUN: usize = 28;
const RUN8: usize = RUN * 8;

// Bytes for the five bit grids: 4h + 3w + 1 runs. The real 141x141 input
// needs 27 KiB; up to 152x152 fits. Bigger grids go to `big_squares`. The
// frontmatter's 32 KiB stack holds it (the default is 16 KiB) and still
// leaves the real input in the module's one 64 KiB page.
const CAP: usize = 1067 * RUN;

// The 8 bytes at p as a little-endian word.
//
// SAFETY: p..p.add(8) must be initialised bytes.
#[inline(always)]
unsafe fn word(p: *const u8) -> u64 {
    // SAFETY: the caller's promise.
    u64::from_le(unsafe { p.cast::<u64>().read_unaligned() })
}

// Step i of a walk: one bit string in each of three grids, the one in grid
// j starting at bit s[j] (0..8) of the byte p[j] + i * RUN (i * 2 * RUN for
// the last grid, the diagonals). Returns how many t have bit t set in all
// three, for t in 0..56 (K - 1) + 64 - max(s): word j is the 8 bytes 7j
// on, so it starts 56 bits after word j - 1, and `mask` (the bits from 8 -
// max(s) up) drops the t that word j - 1 already counted.
//
// SAFETY: the 7 (K - 1) + 8 bytes at each of the three must be
// initialised, and in the allocation its p[j] points into.
#[inline(always)]
unsafe fn step<const K: usize>(p: [*const u8; 3], s: [u32; 3], mask: u64, i: usize) -> usize {
    let mut c = 0;
    let mut j = 0;
    while j < K {
        // SAFETY: the caller's promise.
        let all = unsafe { word(p[0].add(i * RUN + 7 * j)) >> s[0] & word(p[1].add(i * RUN + 7 * j)) >> s[1] & word(p[2].add(i * 2 * RUN + 7 * j)) >> s[2] };
        c += (if j == 0 { all } else { all & mask }).count_ones() as usize;
        j += 1;
    }
    c
}

// The sum of `step` over i in 0..n, from p = [p0, p1, p2] and s = [s0, s1,
// s2] (apart, as arrays would go through memory).
//
// Tuned for the board's Wasmtime (Cranelift, x86-64), which lays out the
// loads in program order but computes everything else only where something
// with an effect needs it. Without one per step, all the words of a block
// are loaded first and spilled to the stack. So the running count goes to
// `sink` (never read) with a volatile write every two steps, which makes
// Cranelift finish them there, in registers: 10 instructions a word and
// one for the write (every step for K > 1). That also needs the steps' offsets folded into the
// loads, which LLVM's loop strength reduction undoes (it rebuilds the
// addresses as wrapping adds, and wasm can only fold an add that can't
// wrap): hence `-disable-lsr` in the frontmatter.
//
// SAFETY: `step`'s for every i in 0..n, with two more runs in the
// allocation after the start of the last string of the diagonals. `sink`
// must be valid for writes.
#[inline(never)]
unsafe fn strips<const K: usize>(p0: *const u8, p1: *const u8, p2: *const u8, s0: u32, s1: u32, s2: u32, mask: u64, n: usize, sink: *mut usize) -> usize {
    let (mut p, s) = ([p0, p1, p2], [s0, s1, s2]);
    let mut count = 0;
    // Steps i and i + 1 from p, for each i given.
    macro_rules! pairs {
        ($($i:literal)*) => {$(
            // SAFETY: the caller's promise: these are steps below n.
            count += unsafe { step::<K>(p, s, mask, $i) };
            if K > 1 {
                // SAFETY: the caller's promise.
                unsafe { sink.write_volatile(count) };
            }
            // SAFETY: as above.
            count += unsafe { step::<K>(p, s, mask, $i + 1) };
            // SAFETY: the caller's promise.
            unsafe { sink.write_volatile(count) };
        )*};
    }
    // The next steps start m steps on.
    macro_rules! skip {
        ($m:literal) => {
            // SAFETY: at most two runs past the last string read, and the
            // caller's buffer has those.
            p = unsafe { [p[0].add($m * RUN), p[1].add($m * RUN), p[2].add($m * 2 * RUN)] }
        };
    }
    // 32 steps at a time, then what is left, biggest part first.
    let mut blocks = n / 32;
    while blocks != 0 {
        pairs!(0 2 4 6 8 10 12 14 16 18 20 22 24 26 28 30);
        skip!(32);
        blocks -= 1;
    }
    if n & 16 != 0 {
        pairs!(0 2 4 6 8 10 12 14);
        skip!(16);
    }
    if n & 8 != 0 {
        pairs!(0 2 4 6);
        skip!(8);
    }
    if n & 4 != 0 {
        pairs!(0 2);
        skip!(4);
    }
    if n & 2 != 0 {
        pairs!(0);
        skip!(2);
    }
    if n & 1 != 0 {
        // SAFETY: the caller's promise: the last step.
        count += unsafe { step::<K>(p, s, mask, 0) };
        // SAFETY: the caller's promise.
        unsafe { sink.write_volatile(count) };
    }
    count
}

// The count for a grid too big for the bit grids, straight from the
// input, one candidate at a time. Same squares as `solve`; every lookup
// is checked, so no input reads out of bounds.
fn big_squares(g: &[u8], stride: usize, w: usize, h: usize) -> usize {
    let at = |x: usize, y: usize| g.get(y * stride + x) == Some(&b'#');
    let mut count = 0;
    for (i, &c) in g.iter().enumerate() {
        let (x, y) = (i % stride, i / stride);
        if c != b'#' || x + 1 >= w || y + 1 >= h {
            continue;
        }
        for b in 0..=x.min(h - 2 - y) {
            for a in 1..=(w - 1 - x).min(h - 1 - y - b) {
                count += (at(x + a, y + b) && at(x - b, y + a) && at(x + a - b, y + b + a)) as usize;
            }
        }
    }
    count
}

fn solve(g: &[u8]) -> usize {
    let len = g.len();
    // The grid is rectangular: every row is `stride` bytes apart (line plus
    // "\n" or "\r\n"), so (x, y) is the byte at y * stride + x, with x <=
    // w and y < h. A '\r' column counts in w but holds no '#'. For ragged
    // input the answer may be wrong, but every '#' still lands inside the
    // grids.
    let stride = g.iter().position(|&b| b == b'\n').map_or(len + 1, |i| i + 1);
    let w = stride - 1;
    let h = len.div_ceil(stride);
    if w < 2 || h < 2 {
        return 0;
    }
    // (x, y), x in 0..=w, is bit x of run h - 1 - y of rows, bit w - x of
    // run y of rrows, bit y of run x of cols, bit (x + y) / 2 of run x +
    // h - 1 - y of diags and bit (y - x + w) / 2 of run x + y of antis. The
    // grids follow each other in buf: h, h, w + 1, w + h and w + h runs.
    //
    // With w <= RUN8 - 65 and h <= RUN8 all those bits are inside their
    // runs ((w + h) / 2 <= RUN8 - 65 too: w + h is at most 306 when the
    // grids fit CAP), and each run of rows, rrows, diags and antis ends in
    // at least 64 zero bits. So an 8-byte read from the byte of any grid
    // cell's bit stays in buf, and where a walk has left the grid, the
    // bits it reads are zero in at least one of its three grids:
    // - past the right or left edge: in rows and rrows (column w is the
    //   line ending, never '#');
    // - past the bottom: in diags and antis, where a cell below the grid
    //   has a bit of its own, never set.
    // A walk of two or three words a step reads 15 or 22 bytes from each
    // string's first byte. Its strings are at least 58 or 114 places long,
    // which keeps the first bit in rows, rrows, diags and antis below 112
    // or 56 (w + h <= 306), so those reads stay in their runs and the above
    // holds. In cols they may run on into the next runs (garbage), but
    // they are still in buf, and every place past a string's end is past
    // an edge or the bottom, so zero in one of the other two grids.
    let size = (4 * h + 3 * w + 1) * RUN;
    if w > RUN8 - 65 || h > RUN8 || size > CAP {
        return big_squares(g, stride, w, h);
    }
    // Only buf[..size] is used, and it is zeroed first: the rest stays
    // untouched (no fresh stack pages). The two runs more than CAP are for
    // `strips`, which may point (not read) that far past its last string.
    let mut buf = [const { MaybeUninit::<u8>::uninit() }; CAP + 2 * RUN];
    // SAFETY: size <= CAP, so all of it is inside buf, and every offset
    // here is below size; `fill` gets the zeroed grids it asks for.
    let (rows, rrows, cols, diags, antis) = unsafe {
        let rows = buf.as_mut_ptr().cast::<u8>();
        rows.write_bytes(0, size);
        fill(g, stride, h, rows);
        let rows = rows.cast_const();
        let cols = rows.add(2 * h * RUN);
        let diags = cols.add((w + 1) * RUN);
        (rows, rows.add(h * RUN), cols, diags, diags.add((w + h) * RUN))
    };

    // Each A = (x, y) with x <= w - 2 and y <= h - 2 (any other has no
    // room for a square), a column at a time.
    let mut sink = 0;
    let mut count = 0;
    for x in 0..w - 1 {
        // Three strings per step of the walk, t the place in them. On the
        // left the steps are b in 0..=x, with a = t + 1: B = (x + a, y + b)
        // along row y + b, D = (x - b, y + a) down column x - b, C = (x - b
        // + a, y + b + a) down diagonal x - y - 2b. On the right they are a
        // in 1..=w - 1 - x, with b = t: B = (x + a, y + b) down column x +
        // a, D = (x - b, y + a) left along row y + a, C = (x + a - b, y + a
        // + b) down anti-diagonal x + y + 2a. Either way a step's string is
        // as long as a and b <= x, a <= w - 1 - x and a + b <= room let it
        // be, so not past `long`.
        let left = 2 * x + 2 <= w;
        let (steps, long) = if left { (x + 1, w - 1 - x) } else { (w - 1 - x, x + 1) };
        let mut base = 0;
        while base < h - 1 {
            // SAFETY: base <= h - 2, so the read starts inside column x's
            // run and ends in buf (diags come after cols). Keep y <= h - 2
            // only.
            let mut ys = unsafe { word(cols.add(x * RUN + base / 8)) } & !0 >> (64 - (h - 1 - base).min(56));
            while ys != 0 {
                let y = base + ys.trailing_zeros() as usize;
                ys &= ys - 1;
                // a + b <= room.
                let room = h - 1 - y;
                // The grids of the rows, columns and diagonals walked, and
                // place 0's bit in each run.
                let (grids, bit) = if left {
                    ([rows, cols, diags], [x + 1, y + 1, (x + y) / 2 + 1])
                } else {
                    ([rrows, cols, antis], [w - x, y, (y + w - x) / 2])
                };
                // n steps (b or a <= room - 1), and strings up to len
                // places long: K words a step, each 56 places on from the
                // last, cover 56 (K - 1) + 64 - smax.
                let n = steps.min(room);
                let len = long.min(room);
                // The runs of the first step taken: on the left the
                // biggest b, n - 1 (rows are kept bottom first), on the
                // right a = 1.
                let run = if left { [room + 1 - n, x + 1 - n, x + room + 2 - 2 * n] } else { [y + 1, x + 1, x + y + 2] };
                let shift = bit.map(|at| at as u32 & 7);
                let smax = shift[0].max(shift[1]).max(shift[2]);
                let mask = !0u64 << (8 - smax);
                // SAFETY: for these n steps, place 0 is a grid cell in all
                // three strings: bit bit[j] of run run[j] of grid j for
                // the first, and of the next run (the next but one for the
                // diagonals) for each further step. So the words `strips`
                // reads are in buf, and past a string's end (a > w - 1 - x
                // or b > x: right or left edge; a + b > room: bottom) one
                // of the three is zero (above). len <= w - 1 <= 158 < 169,
                // so three words are enough.
                count += unsafe {
                    let p = [0, 1, 2].map(|j| grids[j].add(run[j] * RUN + bit[j] / 8));
                    if len <= 64 - smax as usize {
                        strips::<1>(p[0], p[1], p[2], shift[0], shift[1], shift[2], mask, n, &raw mut sink)
                    } else if len <= 120 - smax as usize {
                        strips::<2>(p[0], p[1], p[2], shift[0], shift[1], shift[2], mask, n, &raw mut sink)
                    } else {
                        strips::<3>(p[0], p[1], p[2], shift[0], shift[1], shift[2], mask, n, &raw mut sink)
                    }
                };
            }
            base += 56;
        }
    }
    count
}

// Bit i is set when byte start + i of g is '#' (with `rev`, byte start + 15
// - i), for i in 0..16. Bytes outside g count as not '#'.
#[inline(never)]
#[cold]
fn mask16_slow(g: &[u8], start: isize, rev: bool) -> u32 {
    let mut m = 0;
    for i in 0..16 {
        let p = start + i as isize;
        if p >= 0 && g.get(p as usize) == Some(&b'#') {
            m |= 1 << if rev { 15 - i } else { i };
        }
    }
    m
}

// mask16_slow for 16 bytes all in g, as one SIMD compare on wasm.
//
// SAFETY: g[start..start + 16] must be in bounds.
#[inline]
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
unsafe fn mask16_fast(g: &[u8], start: usize, rev: bool) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        use core::arch::wasm32::*;
        // SAFETY: the caller's promise.
        let mut v = unsafe { v128_load(g.as_ptr().add(start).cast()) };
        if rev {
            v = u8x16_swizzle(v, u8x16(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0));
        }
        u8x16_bitmask(u8x16_eq(v, u8x16_splat(b'#'))) as u32
    }
    #[cfg(not(target_arch = "wasm32"))]
    mask16_slow(g, start as isize, rev)
}

// Sets the bit of every '#' of g in the five grids (see `solve` for g, the
// grids and their bits), but for x = w (the line ending, or ragged input).
//
// SAFETY: `rows` must point to the grids of a grid `stride - 1` wide and h
// high, all zero, with g.len() <= h * stride and stride - 1 <= RUN8 - 65.
#[inline(never)]
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
unsafe fn fill(g: &[u8], stride: usize, h: usize, rows: *mut u8) {
    let w = stride - 1;
    // SAFETY: the grids are h, h, w + 1, w + h and w + h runs.
    let (rrows, cols, diags, antis) = unsafe {
        let cols = rows.add(2 * h * RUN);
        let diags = cols.add((w + 1) * RUN);
        (rows.add(h * RUN), cols, diags, diags.add((w + h) * RUN))
    };
    // A row's x in 0..w, and w - x in 1..=w, 16 bits at a time: chunk j of
    // rows is x = 16j + i, of rrows x = w - 16j - i (bytes w - 16j - 15 +
    // i, reversed). The last chunks are cut to x < w and x >= 0.
    let chunks = w.div_ceil(16);
    let rchunks = (w + 1).div_ceil(16);
    let last = 0xffff >> (16 * chunks - w);
    let rlast = 0xffff >> (16 * rchunks - (w + 1));
    for y in 0..h {
        let line = y * stride;
        // SAFETY (for the writes): each run is RUN bytes, at least 2 *
        // rchunks of them (w <= RUN8 - 65), and one of its grid's.
        let run = unsafe { rows.add((h - 1 - y) * RUN) }.cast::<u16>();
        let rrun = unsafe { rrows.add(y * RUN) }.cast::<u16>();
        // The bytes both read: line + w + 1 - 16 * rchunks.. and
        // ..line + 16 * chunks (or ..line + w + 1).
        if line + w + 1 >= 16 * rchunks && line + (16 * chunks).max(w + 1) <= g.len() {
            let rstart = line + w + 1 - 16 * rchunks;
            for j in 0..chunks - 1 {
                // SAFETY: in bounds (above).
                unsafe { run.add(j).write_unaligned(mask16_fast(g, line + 16 * j, false) as u16) };
            }
            unsafe { run.add(chunks - 1).write_unaligned((mask16_fast(g, line + 16 * (chunks - 1), false) & last) as u16) };
            // Chunk 0 drops x = w (bit 0), the last x < 0.
            unsafe { rrun.write_unaligned((mask16_fast(g, line + w - 15, true) & !1 & if rchunks == 1 { rlast } else { !0 }) as u16) };
            for j in 1..rchunks - 1 {
                unsafe { rrun.add(j).write_unaligned(mask16_fast(g, line + w - 15 - 16 * j, true) as u16) };
            }
            if rchunks > 1 {
                unsafe { rrun.add(rchunks - 1).write_unaligned((mask16_fast(g, rstart, true) & rlast) as u16) };
            }
        } else {
            for j in 0..rchunks {
                let left = w - 16 * j;
                let m = mask16_slow(g, (line + 16 * j) as isize, false) & if left < 16 { (1u32 << left) - 1 } else { 0xffff };
                unsafe { run.add(j).write_unaligned(m as u16) };
                let m = mask16_slow(g, (line + left) as isize - 15, true) & if j == 0 { !1 } else { !0 } & if left < 15 { (2u32 << left) - 1 } else { 0xffff };
                unsafe { rrun.add(j).write_unaligned(m as u16) };
            }
        }
        // The other three grids, a '#' at a time.
        let run = run.cast::<u64>();
        for q in 0..chunks.div_ceil(4) {
            // SAFETY: inside the run (8 * chunks.div_ceil(4) <= RUN).
            let mut m = u64::from_le(unsafe { run.add(q).read_unaligned() });
            while m != 0 {
                let x = 64 * q + m.trailing_zeros() as usize;
                m &= m - 1;
                let set = |grid: *mut u8, run: usize, bit: usize| {
                    // SAFETY: x < w and y < h: each run is one of its
                    // grid's and the bit is in it (the caller's promise).
                    unsafe { *grid.add(run * RUN + bit / 8) |= 1 << (bit & 7) }
                };
                set(cols, x, y);
                set(diags, x + h - 1 - y, (x + y) / 2);
                set(antis, x + y, (y + w - x) / 2);
            }
        }
    }
}

fn main() {
    aoc::answer(solve(aoc::input()) as u64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_1() {
        assert_eq!(solve(include_bytes!("example-p2-1.txt")), 1);
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_bytes!("example-p2-2.txt")), 1);
    }

    #[test]
    fn example_3() {
        assert_eq!(solve(include_bytes!("example-p2-3.txt")), 1);
    }

    #[test]
    fn example_4() {
        assert_eq!(solve(include_bytes!("example-p2-4.txt")), 1);
    }

    #[test]
    fn example_5() {
        assert_eq!(solve(include_bytes!("example-p2-5.txt")), 6);
    }

    #[test]
    fn example_6() {
        assert_eq!(solve(include_bytes!("example-p2-6.txt")), 6);
    }

    #[test]
    fn example_7() {
        assert_eq!(solve(include_bytes!("example-p2-7.txt")), 5);
    }

    #[test]
    fn example_8() {
        assert_eq!(solve(include_bytes!("example-p2-8.txt")), 196);
    }

    #[test]
    fn crlf_and_no_final_newline() {
        let lf = include_str!("example-p2-8.txt");
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(solve(crlf.as_bytes()), 196);
        assert_eq!(solve(crlf.trim_end().as_bytes()), 196);
        assert_eq!(solve(lf.trim_end().as_bytes()), 196);
        let six = include_str!("example-p2-6.txt").replace('\n', "\r\n");
        assert_eq!(solve(six.trim_end().as_bytes()), 6);
    }

    // D = (-2, 2) would be the last byte of row 1 in flat offsets.
    #[test]
    fn no_wrap_left() {
        assert_eq!(solve(b"#....\n....#\n..#..\n.....\n#....\n"), 0);
    }

    // B = (4, 0) and C = (4, 2) would be the first bytes of rows 1 and 3.
    #[test]
    fn no_wrap_right() {
        assert_eq!(solve(b"..#\n#..\n..#\n#..\n"), 0);
        assert_eq!(solve(b"..#\r\n#..\r\n..#\r\n#.."), 0);
    }

    // Corners above row 0 or below the last row: the reference's other
    // rotation of these pairs would need them.
    #[test]
    fn no_corner_outside_rows() {
        assert_eq!(solve(b"#.#\n"), 0);
        assert_eq!(solve(b".#.\n#.#\n"), 0);
        assert_eq!(solve(b"#.#\n.#.\n"), 0);
        assert_eq!(solve(b".#.\n#.#\n.#.\n"), 1);
    }

    #[test]
    fn degenerate() {
        assert_eq!(solve(b""), 0);
        assert_eq!(solve(b"\n"), 0);
        assert_eq!(solve(b"#"), 0);
        assert_eq!(solve(b"####\n"), 0);
        assert_eq!(solve(b"#\n#\n#\n#\n"), 0);
        assert_eq!(solve(b"##\n##"), 1);
    }

    // Tall and wide thin grids (w + h past CAP / 16; on wasm32 the 3-wide
    // one's grid sizes would overflow usize) go to big_squares.
    #[test]
    fn thin_grids() {
        let tall = format!("...\n{}.##\n.##\n", "...\n".repeat(185_000));
        assert_eq!(solve(tall.as_bytes()), 1);
        let wide = format!("{0}##\n{0}##\n", ".".repeat(5000));
        assert_eq!(solve(wide.as_bytes()), 1);
    }

    // A tilted square (v = (3, 1)) and an axis one in a grid too big for
    // the bit grids, so big_squares counts them.
    #[test]
    fn big_grid() {
        let (w, h) = (300, 200);
        let mut g = vec![b'.'; (w + 1) * h];
        for y in 0..h {
            g[y * (w + 1) + w] = b'\n';
        }
        for (x, y) in [(100, 0), (103, 1), (102, 4), (99, 3), (0, 190), (9, 190), (0, 199), (9, 199)] {
            g[y * (w + 1) + x] = b'#';
        }
        assert_eq!(solve(&g), 2);
    }

    // Both paths agree on mixed grids, dense and sparse, w != h, up to the
    // biggest the bit grids take.
    #[test]
    fn bit_grids_match_big_squares() {
        let mut s = 1u32;
        let sizes = [(40, 30, 30), (17, 60, 60), (64, 9, 90), (57, 57, 8), (5, 70, 100), (150, 150, 10), (120, 70, 50), (60, 220, 40), (70, 200, 60), (59, 169, 50), (80, 190, 30)];
        for (w, h, pct) in sizes {
            let mut g = Vec::new();
            for _ in 0..h {
                for _ in 0..w {
                    s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    g.push(if (s >> 16) % 100 < pct { b'#' } else { b'.' });
                }
                g.push(b'\n');
            }
            assert_eq!(solve(&g), big_squares(&g, w + 1, w, h), "{w}x{h}");
        }
    }
}
