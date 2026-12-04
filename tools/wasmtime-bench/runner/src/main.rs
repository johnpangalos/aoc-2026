// A stand-in for the leaderboard's runner, written for this repo from the
// board's description of how it measures
// (https://run-my-wasm.jactor.dev/leaderboards/aoc-2026/benchmark), because
// the board's own source can't be fetched from CI. Same engine version and
// config: the module is compiled ahead of time, loaded into an engine with
// compilation disabled, and each sample runs a fresh instance with stdin as an
// in-memory pipe, `/input.txt` preopened read-only, an epoch deadline and a
// watchdog thread. A sample's time is the thread-CPU time of instantiate plus
// `_start`. 5 warmups (the first run among them), then 21 samples; prints the
// median and min in ns and the module's stdout as one line of JSON.
//
// Usage: board-runner module.wasm < input.txt

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rustix::time::{ClockId, clock_gettime};
use wasmtime::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::p1::{self, WasiP1Ctx};
use wasmtime_wasi::p2::pipe::{MemoryInputPipe, MemoryOutputPipe};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtxBuilder};

const WARMUPS: usize = 5;
const SAMPLES: usize = 21;

struct Guest {
    wasi: WasiP1Ctx,
    limits: StoreLimits,
}

fn cpu_ns() -> u64 {
    let t = clock_gettime(ClockId::ThreadCPUTime);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

type Error = Box<dyn std::error::Error + Send + Sync>;

// One fresh instance: returns its stdout and the CPU time of instantiate +
// _start.
fn sample(
    pre: &wasmtime::InstancePre<Guest>,
    engine: &Engine,
    dir: &Path,
    name: &str,
    input: &[u8],
) -> Result<(Vec<u8>, u64), Error> {
    let stdout = MemoryOutputPipe::new(16 * 1024 + 1);
    let mut wasi = WasiCtxBuilder::new();
    wasi.args(&[name])
        .envs(&[("INPUT_PATH", "/input.txt"), ("WASI_INPUT", "/input.txt")])
        .stdin(MemoryInputPipe::new(input.to_vec()))
        .stdout(stdout.clone())
        .stderr(MemoryOutputPipe::new(16 * 1024 + 1))
        .allow_blocking_current_thread(true)
        .allow_tcp(false)
        .allow_udp(false);
    wasi.preopened_dir(dir, "/", FsPerms::ReadOnly)?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(128 << 20)
        .table_elements(100_000)
        .instances(1)
        .tables(4)
        .memories(1)
        .build();
    let mut store = Store::new(engine, Guest { wasi: wasi.build_p1(), limits });
    store.limiter(|g| &mut g.limits);
    store.set_epoch_deadline(1);

    let mut cpu = 0;
    let result: Result<(), Error> = thread::scope(|s| {
        // Watchdog: interrupts the guest after 4 s, as the board does.
        let (done, wait) = mpsc::channel::<()>();
        s.spawn(move || {
            if wait.recv_timeout(Duration::from_secs(4)) == Err(mpsc::RecvTimeoutError::Timeout) {
                engine.increment_epoch();
            }
        });
        let run = (|| {
            let t = cpu_ns();
            let instance = pre.instantiate(&mut store)?;
            cpu += cpu_ns() - t;
            let start = instance.get_typed_func::<(), ()>(&mut store, "_start")?;
            let t = cpu_ns();
            let r = start.call(&mut store, ());
            cpu += cpu_ns() - t;
            match r {
                Ok(()) => Ok(()),
                Err(e) if matches!(e.downcast_ref::<I32Exit>(), Some(I32Exit(0))) => Ok(()),
                Err(e) => Err(e.into()),
            }
        })();
        drop(done);
        run
    });
    result?;
    Ok((stdout.contents().to_vec(), cpu))
}

fn main() -> Result<(), Error> {
    let path = std::env::args().nth(1).ok_or("usage: board-runner module.wasm < input.txt")?;
    let wasm = std::fs::read(&path)?;
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    if input.len() > 1 << 20 {
        return Err("input exceeds limit".into());
    }

    // Compile ahead of time, then load with compilation off.
    let artifact = Engine::new(Config::new().epoch_interruption(true))?.precompile_module(&wasm)?;
    let engine = Engine::new(Config::new().epoch_interruption(true).enable_compiler(false))?;
    // SAFETY: the artifact was just produced by precompile_module above, with
    // the same Wasmtime build and a matching config.
    let module = unsafe { Module::deserialize(&engine, &artifact) }?;
    let mut linker = Linker::new(&engine);
    p1::add_to_linker_sync(&mut linker, |g: &mut Guest| &mut g.wasi)?;
    let pre = linker.instantiate_pre(&module)?;

    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("input.txt"), &input)?;
    let name = Path::new(&path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());

    let (first, _) = sample(&pre, &engine, dir.path(), &name, &input)?;
    let mut cpu = Vec::with_capacity(SAMPLES);
    for i in 1..WARMUPS + SAMPLES {
        let (out, ns) = sample(&pre, &engine, dir.path(), &name, &input)?;
        if out != first {
            return Err("inconsistent output".into());
        }
        if i >= WARMUPS {
            cpu.push(ns);
        }
    }
    cpu.sort_unstable();
    let stdout = String::from_utf8_lossy(&first).replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    writeln!(
        io::stdout(),
        "{{\"stdout\":\"{stdout}\",\"cpuMedianNs\":{},\"cpuMinNs\":{}}}",
        cpu[SAMPLES / 2],
        cpu[0]
    )?;
    Ok(())
}
