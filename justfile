# Flags on every recipe: -d/--day (default: latest day_NN), -p/--part (default: 1),
# -o/--opt (use the optimised day_NN/part_P_opt.rs instead of part_P.rs)
# e.g. `just run -d 3 -p 2`, `just test`, `just example --day 1`, `just wasm -d 1 --opt`

latest := `ls -d day_* 2>/dev/null | sed 's/day_0*//' | sort -n | tail -1`

# Each script builds in its own target dir (target/day_NN/part_P[_opt]). The
# user's part_P.rs scripts share package names (`part_1`, `part_2`), and in one
# shared target dir cargo would find its fingerprint fresh and run whichever
# day's same-named binary was built last.

_default:
    @just --list

# Run against input.txt  [-d DAY] [-p PART] [-o]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
[arg("opt", long="opt", short="o", value="_opt")]
run day=latest part="1" opt="": (_solve day part opt "input")

# Run against example.txt  [-d DAY] [-p PART] [-o]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
[arg("opt", long="opt", short="o", value="_opt")]
example day=latest part="1" opt="": (_solve day part opt "example")

# Run the #[cfg(test)] tests  [-d DAY] [-p PART] [-o]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
[arg("opt", long="opt", short="o", value="_opt")]
test day=latest part="1" opt="":
    dir=$(printf 'day_%02d' {{day}}); \
    CARGO_TARGET_DIR="target/$dir/part_{{part}}{{opt}}" \
    cargo -Zscript test --quiet --manifest-path "$dir/part_{{part}}{{opt}}.rs"

# Build the wasm for run-my-wasm  [-d DAY] [-p PART] [-o]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
[arg("opt", long="opt", short="o", value="_opt")]
wasm day=latest part="1" opt="":
    ./build-wasm.sh {{day}} {{part}} {{opt}}

# Scaffold the next day  [-d DAY]
[arg("day", long="day", short="d")]
new day="":
    ./new-day.sh {{day}}

_solve day part opt file:
    #!/bin/sh
    set -eu
    dir=$(printf 'day_%02d' {{day}})
    CARGO_TARGET_DIR="target/$dir/part_{{part}}{{opt}}" \
      cargo -Zscript --quiet "$dir/part_{{part}}{{opt}}.rs" < "$dir/{{file}}.txt"
