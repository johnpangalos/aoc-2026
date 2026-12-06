#!/bin/sh
# Usage: sh tools/wasmtime-bench/firecracker/run.sh input.txt rounds a.wasm [b.wasm ...]
# Runs batch.sh inside a Firecracker microVM, the way the board's runner runs
# inside a Cloudflare Container: 1 vCPU, a debian:bookworm-slim root
# filesystem, the runner as uid 65534. Prints batch.sh's table (stdout) and
# the guest's G01-INFO lines (stderr). Linux x86-64 only; needs /dev/kvm,
# docker and sudo (for unpacking the image and mkfs). The workflow
# (.github/workflows/board-bench.yml) sets everything below.
#
# Required env: FC (firecracker binary), KERNEL (guest vmlinux), RUNNER
# (board-runner built for bookworm glibc), IMAGE (debian:bookworm-slim, pinned).
# Knobs (all optional; defaults model a standard-2 Cloudflare Container):
#   FC_VCPUS=1  FC_MEM_MIB=6144  FC_HUGE=None|Transparent|2M
#   FC_BOOT_EXTRA="mitigations=off ..." (appended to the guest's kernel command line)
#   FC_BALLOON=none|fpr|fph (a 0 MiB balloon with free page reporting / hinting)
#   FC_CPU_MAX="100000 100000" (cgroup v2 cpu.max around the bench in the guest)
#   FC_CPU_TEMPLATE=C3|T2|T2S|T2CL (Intel hosts) or T2A (AMD): a static CPUID template
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -lt 3 ]; then
  echo "usage: $0 input.txt rounds a.wasm [b.wasm ...]" >&2
  exit 1
fi
in=$1; rounds=$2; shift 2
: "${FC:?}" "${KERNEL:?}" "${RUNNER:?}" "${IMAGE:?}"
vcpus=${FC_VCPUS:-1}; mem=${FC_MEM_MIB:-6144}; huge=${FC_HUGE:-None}
balloon=${FC_BALLOON:-none}; extra=${FC_BOOT_EXTRA:-}; cpumax=${FC_CPU_MAX:-}
tmpl=${FC_CPU_TEMPLATE:-None}
case "$vcpus$mem$rounds" in *[!0-9]*) echo "FC_VCPUS, FC_MEM_MIB, rounds: numbers" >&2; exit 1 ;; esac
case "$tmpl" in None|C3|T2|T2S|T2CL|T2A) ;; *) echo "FC_CPU_TEMPLATE: C3|T2|T2S|T2CL|T2A" >&2; exit 1 ;; esac
case "$huge" in None|Transparent|2M) ;; *) echo "FC_HUGE: None|Transparent|2M" >&2; exit 1 ;; esac
case "$extra$cpumax" in *[!A-Za-z0-9=_.,\ -]*) echo "FC_BOOT_EXTRA/FC_CPU_MAX: odd characters" >&2; exit 1 ;; esac

work=$(mktemp -d "${TMPDIR:-/tmp}/fc.XXXXXX")
root=$work/root
mkdir "$root"
cid=$(docker create "$IMAGE" /bin/true)
docker export "$cid" | sudo tar -x -C "$root"
docker rm "$cid" > /dev/null
sudo mkdir -p "$root/g01/c"
sudo install -m 755 "$here/init.sh" "$root/g01/init"
sudo install -m 755 "$RUNNER" "$root/g01/board-runner"
sudo install -m 644 "$here/../batch.sh" "$root/g01/batch.sh"
sudo install -m 644 "$in" "$root/g01/input.txt"
for w in "$@"; do sudo install -m 644 "$w" "$root/g01/c/"; done
printf 'ROUNDS=%s\nCPU_MAX="%s"\n' "$rounds" "$cpumax" | sudo tee "$root/g01/env" > /dev/null
truncate -s 1G "$work/rootfs.ext4"
sudo mkfs.ext4 -q -F -d "$root" "$work/rootfs.ext4"
sudo rm -rf "$root"

case "$balloon" in
  none) bal= ;;
  fpr) bal=', "balloon": {"amount_mib": 0, "deflate_on_oom": false, "free_page_reporting": true}' ;;
  fph) bal=', "balloon": {"amount_mib": 0, "deflate_on_oom": false, "free_page_hinting": true}' ;;
  *) echo "FC_BALLOON: none|fpr|fph" >&2; exit 1 ;;
esac
cat > "$work/vm.json" <<EOF
{
  "boot-source": {
    "kernel_image_path": "$KERNEL",
    "boot_args": "console=ttyS0 reboot=k panic=1 pci=off rw quiet loglevel=3 init=/g01/init $extra"
  },
  "drives": [{"drive_id": "root", "path_on_host": "$work/rootfs.ext4", "is_root_device": true, "is_read_only": false}],
  "machine-config": {"vcpu_count": $vcpus, "mem_size_mib": $mem, "smt": false, "huge_pages": "$huge", "cpu_template": "$tmpl"}$bal
}
EOF
echo "vm: $vcpus vCPU, $mem MiB, huge_pages $huge, balloon $balloon, cpu template $tmpl, cpu.max '${cpumax}', boot extra '${extra}'" >&2
timeout 60m "$FC" --no-api --config-file "$work/vm.json" < /dev/null > "$work/console.log" 2>&1 || true
tr -d '\r' < "$work/console.log" > "$work/console.txt"
grep '^G01-INFO' "$work/console.txt" >&2 || true
if ! grep -q '^G01-END 0$' "$work/console.txt"; then
  echo "microVM bench failed; console:" >&2
  tail -n 60 "$work/console.txt" >&2
  exit 1
fi
sed -n '/^G01-BEGIN$/,/^G01-END/p' "$work/console.txt" | sed '1d;$d' | grep -v '^\['
rm -rf "$work"
