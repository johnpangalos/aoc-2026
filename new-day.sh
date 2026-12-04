#!/bin/sh
# Usage: ./new-day.sh [day]   (defaults to the day after the latest day_NN)
# Creates day_NN/ with part scripts and input files, then refreshes the
# rust-analyzer linkedProjects list in .zed/settings.json.
set -eu
cd "$(dirname "$0")"

if [ $# -ge 1 ]; then
  day=$1
else
  last=$(ls -d day_* 2>/dev/null | sed 's/day_0*//' | sort -n | tail -1)
  day=$(( ${last:-0} + 1 ))
fi
dir=$(printf 'day_%02d' "$day")

if [ -e "$dir" ]; then
  echo "$dir already exists" >&2
  exit 1
fi

mkdir "$dir"
touch "$dir/input.txt" "$dir/example.txt"
for part in 1 2; do
  # A unique package name (part_P_opt.rs files use day_NN_part_P):
  # same-named scripts would share build outputs.
  cat > "$dir/part_$part.rs" <<EOF
#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "${dir}_part_${part}_ref"
edition = "2024"
[dependencies]
---

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let answer = input.lines().count();
    println!("{answer}");
}
EOF
  chmod +x "$dir/part_$part.rs"
done

mkdir -p .zed
paths=$(ls day_*/*.rs | sed 's/.*/"&"/' | paste -sd, -)
cat > .zed/settings.json <<EOF
{
  "lsp": {
    "rust-analyzer": {
      "initialization_options": {
        "linkedProjects": [$paths]
      }
    }
  }
}
EOF

echo "created $dir — restart rust-analyzer in Zed to pick it up"
