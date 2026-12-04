# Flags on every recipe: -d/--day (default: latest day_NN), -p/--part (default: 1),
# -o/--opt (use the optimised day_NN/part_P_opt.rs instead of part_P.rs)
# e.g. `just run -d 3 -p 2`, `just test`, `just example --day 1`, `just wasm -d 1 --opt`

latest := `ls -d day_* 2>/dev/null | sed 's/day_0*//' | sort -n | tail -1`

export CARGO_TARGET_DIR := "target"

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
    cargo -Zscript test --quiet --manifest-path $(printf 'day_%02d' {{day}})/part_{{part}}{{opt}}.rs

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
    cargo -Zscript --quiet "$dir/part_{{part}}{{opt}}.rs" < "$dir/{{file}}.txt"
