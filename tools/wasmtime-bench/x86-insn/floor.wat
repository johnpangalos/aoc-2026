;; I/O floor for a one-page solution: reads stdin to EOF through a 3072-byte
;; buffer (iovec and byte count in the same 4 KiB page), then writes "0\n".
(module
  (import "wasi_snapshot_preview1" "fd_read" (func $fd_read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write" (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "_start")
    (i32.store (i32.const 16384) (i32.const 17408))
    (loop $read
      (i32.store (i32.const 16388) (i32.const 3072))
      (if (call $fd_read (i32.const 0) (i32.const 16384) (i32.const 1) (i32.const 16392))
        (then (unreachable)))
      (br_if $read (i32.load (i32.const 16392))))
    (i32.store16 (i32.const 17408) (i32.const 0x0a30))
    (i32.store (i32.const 16388) (i32.const 2))
    (if (call $fd_write (i32.const 1) (i32.const 16384) (i32.const 1) (i32.const 16392))
      (then (unreachable)))))
