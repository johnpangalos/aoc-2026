// Solutions without the `chunked` feature don't declare it: no warning.
#![allow(unexpected_cfgs)]
// Minimal I/O for solutions: `input()` returns all of stdin as bytes,
// `answer(n)` prints n and a newline.
//
// On wasm32-wasip1 this calls WASI directly, with no std, allocator or
// formatting, so the module stays tiny and starts fast. Elsewhere it uses
// std, so `just run`, `just example` and `just test` work natively.
//
// A solution opts in with (and gives its package a unique `name` in the
// frontmatter: same-named scripts build to the same output file and can
// pick up each other's binary):
//
//     #![cfg_attr(target_os = "wasi", no_std, no_main)]
//     #[path = "../aoc.rs"]
//     mod aoc;
//
// and then calls `aoc::input()` / `aoc::answer(n)` from `fn main()`.
//
// A solution that can work through its input in pieces can instead declare
// the `chunked` feature in its frontmatter:
//
//     [features]
//     default = ["chunked"]
//     chunked = []
//
// and call `aoc::for_each_chunk(|chunk| ...)` in place of `input()` (which
// it then doesn't have). Stdin then goes through one reused buffer that
// shares a 4 KiB memory page with the rest of this file's state, so the run
// touches one page for the input whatever its size (each fresh page costs a
// few microseconds). Chunks split the input at arbitrary points (mid-line
// included) and may come in any sizes, so a solution must carry state across
// them. Without the feature, nothing here changes.
// Under no_std anything that panics (unwrap, indexing out of bounds, ...)
// traps. build-wasm.sh sees the `no_std` and links without libc's crt1,
// whose `_start` would otherwise pull in exports and startup code; this
// file supplies `_start` instead (so a plain `cargo build --target
// wasm32-wasip1` of an opted-in solution fails with "duplicate symbol:
// _start"; use build-wasm.sh / `just wasm`). Solutions that don't opt in
// still build with std as before.

#[cfg(target_os = "wasi")]
mod imp {
    use core::arch::wasm32::unreachable;
    use core::mem::MaybeUninit;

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

    // The leaderboard caps input at 1 MiB (the run-my-wasm homepage says
    // input is "up to 1.00 MiB"). The spare byte detects anything longer,
    // which traps instead of being answered from a truncated read.
    #[cfg(not(feature = "chunked"))]
    const CAP: usize = 1 << 20;

    // State fills exactly one 4 KiB page: 37 bytes of fields, then `buf`
    // (the chunk buffer for `chunked` solutions). There is no 1 MiB static
    // buffer: every page of initial memory costs at instantiation (~1 us
    // each in workerd), so the input goes past the end of the statics, into
    // memory grown on demand (see input_start).
    const BUF: usize = 4096 - 37;
    const _: () = assert!(core::mem::offset_of!(State, buf) + BUF == 4096);

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics (and the stack), where
        // nothing else lives; this file's code is the only user of it.
        static __heap_base: u8;
    }

    // All of the module's mutable state, in one static so the small fields
    // sit right before the input: a run touches as few fresh 4 KiB memory
    // pages as possible (in node the first touch of each costs about a
    // microsecond), and `_start` needs no stack frame. `iov`/`nio` are only
    // used by `syscall` and `out` only by `answer`, through raw pointers, one
    // call at a time, and neither hands out a reference that outlives the call.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: MaybeUninit<usize>,
        len: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [MaybeUninit<u8>; 21],
        buf: [u8; BUF],
    }
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: MaybeUninit::uninit(),
        len: 0,
        out: [MaybeUninit::uninit(); 21],
        buf: [0; BUF],
    };

    // Runs one fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how
    // many bytes it moved. Any error traps.
    fn syscall(
        f: unsafe extern "C" fn(u32, *const Iovec, usize, *mut usize) -> u16,
        fd: u32,
        buf: *const u8,
        len: usize,
    ) -> usize {
        let iov = unsafe { &raw mut ST.iov };
        let nio = unsafe { &raw mut ST.nio };
        // SAFETY: iov and nio are only touched here, single-threaded, through
        // raw pointers. WASI writes nio on success (errno 0), so it is
        // initialised when read; an error traps before the read.
        unsafe {
            iov.write(Iovec { buf, len });
            if f(fd, iov, 1, nio.cast()) != 0 {
                unreachable();
            }
            (*nio).assume_init()
        }
    }

    // Where the input starts: the end of the statics (and the stack, which
    // sits below them), the first byte no Rust object owns. Everything from
    // there to the end of memory, including what read_stdin grows, is outside
    // any Rust allocation, so the pointer is made from the plain address
    // (exposed provenance, as for any memory Rust didn't allocate) rather
    // than derived from a static, and the input slice spans no Rust object.
    #[cfg(not(feature = "chunked"))]
    fn input_start() -> *mut u8 {
        core::ptr::with_exposed_provenance_mut((&raw const __heap_base).expose_provenance())
    }

    // Fills memory from input_start() with stdin, growing memory as it
    // fills. Runs once, before `main`, so nothing borrows the input while
    // it is written and `input()` only ever hands out shared slices. Every
    // read is checked at the top of the loop, so len ends up <= CAP even if
    // the runtime reports more bytes than it was asked for.
    #[cfg(not(feature = "chunked"))]
    fn read_stdin() {
        use core::arch::wasm32::{memory_grow, memory_size};
        const PAGE: usize = 65536;
        let start = input_start();
        let mut len = 0;
        loop {
            if len > CAP {
                unreachable();
            }
            // Room up to the end of memory. Nothing else uses memory from
            // `start` on: it is past every static and the stack.
            let mut room = memory_size(0) * PAGE - (start as usize + len);
            if room == 0 {
                // Full: grow by about as much as the input holds so far
                // (at least a page), so a 1 MiB input takes ~5 grows.
                if memory_grow(0, len / PAGE + 1) == usize::MAX {
                    unreachable();
                }
                room = memory_size(0) * PAGE - (start as usize + len);
            }
            // SAFETY: start + len is inside memory, and the next room bytes
            // are too; none of them belong to anything else (above).
            let n = syscall(fd_read, 0, unsafe { start.add(len) }, room.min(CAP + 1 - len));
            if n == 0 {
                break;
            }
            len += n;
        }
        unsafe { ST.len = len };
    }

    #[cfg(not(feature = "chunked"))]
    pub fn input() -> &'static [u8] {
        // SAFETY: start[..len] was written by read_stdin and is no longer
        // written once `main` runs; len <= CAP.
        unsafe { core::slice::from_raw_parts(input_start(), ST.len) }
    }

    // Bytes per chunk: all of `buf`, so ST is one 4 KiB page, as ST starts
    // on a page boundary (it is the first static, right after the stack).
    #[cfg(feature = "chunked")]
    const CHUNK: usize = BUF;
    // The native for_each_chunk mirrors this size; keep the two in step.
    #[cfg(feature = "chunked")]
    const _: () = assert!(CHUNK == super::NATIVE_CHUNK);

    #[cfg(feature = "chunked")]
    pub fn for_each_chunk(mut f: impl FnMut(&[u8])) {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        loop {
            let n = syscall(fd_read, 0, buf, CHUNK);
            if n == 0 {
                break;
            }
            // A runtime claiming more than it was given is broken: trap
            // rather than hand out bytes past the chunk.
            if n > CHUNK {
                unreachable();
            }
            // SAFETY: buf[..n] (n <= CHUNK) was just written by
            // fd_read, and nothing else refers to it: with this feature there
            // is no input(), and the slice handed to f can't outlive this
            // call, so the next fd_read doesn't write under a live borrow.
            f(unsafe { core::slice::from_raw_parts(buf, n) });
        }
    }

    pub fn answer(mut n: u64) {
        // Only the bytes from i on are written and then read.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 20;
        // SAFETY: out is only used here, through raw pointers, and i stays
        // within 0..=20 (at most 20 digits are written below index 20).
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
            // Writing nothing would loop forever, and a runtime claiming more
            // than it was given is broken: trap on both.
            if n == 0 || n > left {
                unreachable();
            }
            // SAFETY: n <= left, so p stays within the written digits.
            p = unsafe { p.add(n) };
            left -= n;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    // The module's entry point. build-wasm.sh links no_std solutions without
    // crt1 (libc's startup code), so this is `_start` itself; returning from
    // it exits with status 0, a trap exits nonzero.
    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        // With `chunked`, main reads stdin itself through for_each_chunk.
        // Its first touch of ST's page is then fd_read's iovec store: a write,
        // which matters. A fresh page that is *read* first is mapped to the
        // shared zero page, and the write that follows takes a second,
        // copy-on-write fault (~30 us more under node).
        #[cfg(not(feature = "chunked"))]
        read_stdin();
        crate::main();
    }
}

#[cfg(not(target_os = "wasi"))]
mod imp {
    use std::io::{Read, Write};

    #[cfg(not(feature = "chunked"))]
    pub fn input() -> &'static [u8] {
        static INPUT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        INPUT.get_or_init(|| {
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
            buf
        })
    }

    pub fn answer(n: u64) {
        writeln!(std::io::stdout(), "{n}").unwrap();
    }

    // Same chunk size as on wasm, so native runs split lines across chunks
    // at the same places.
    #[cfg(feature = "chunked")]
    pub fn for_each_chunk(mut f: impl FnMut(&[u8])) {
        let mut input = Vec::new();
        std::io::stdin().read_to_end(&mut input).unwrap();
        for chunk in input.chunks(super::NATIVE_CHUNK) {
            f(chunk);
        }
    }
}

// 4096 minus the size of the wasm State before its buffer (checked there).
#[cfg(feature = "chunked")]
const NATIVE_CHUNK: usize = 4096 - 37;

pub use imp::answer;
#[cfg(feature = "chunked")]
pub use imp::for_each_chunk;
#[cfg(not(feature = "chunked"))]
pub use imp::input;
