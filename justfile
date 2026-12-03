# Flags on every recipe: -d/--day (default: latest day_NN), -p/--part (default: 1)
# e.g. `just run -d 3 -p 2`, `just test`, `just example --day 1`

latest := `ls -d day_* 2>/dev/null | sed 's/day_0*//' | sort -n | tail -1`

export CARGO_TARGET_DIR := "target"

_default:
    @just --list

# Run against input.txt  [-d DAY] [-p PART]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
run day=latest part="1": (_solve day part "input")

# Run against example.txt  [-d DAY] [-p PART]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
example day=latest part="1": (_solve day part "example")

# Run the #[cfg(test)] tests  [-d DAY] [-p PART]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
test day=latest part="1":
    cargo -Zscript test --quiet --manifest-path $(printf 'day_%02d' {{day}})/part_{{part}}.rs

# Build the wasm for run-my-wasm  [-d DAY] [-p PART]
[arg("day", long="day", short="d", pattern="\\d+")]
[arg("part", long="part", short="p", pattern="1|2")]
wasm day=latest part="1":
    ./build-wasm.sh {{day}} {{part}}

# Scaffold the next day  [-d DAY]
[arg("day", long="day", short="d")]
new day="":
    ./new-day.sh {{day}}

_solve day part file:
    #!/bin/sh
    set -eu
    dir=$(printf 'day_%02d' {{day}})
    cargo -Zscript --quiet "$dir/part_{{part}}.rs" < "$dir/{{file}}.txt"
