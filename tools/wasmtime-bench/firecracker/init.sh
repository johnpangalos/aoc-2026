#!/bin/sh
# PID 1 of the bench microVM (run.sh puts it at /g01/init in the rootfs).
# Mounts the basics, runs batch.sh as uid 65534 (the board's container
# user) on the candidates in /g01/c, prints the table between G01-BEGIN and
# G01-END on the serial console, then reboots, which ends Firecracker.
PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
export PATH
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t tmpfs -o mode=1777 tmp /tmp
[ -e /dev/null ] || mount -t devtmpfs dev /dev
. /g01/env

echo "G01-INFO kernel $(uname -r), $(nproc) vCPU, $(awk '/MemTotal/ {print $2}' /proc/meminfo) kB," \
  "THP $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
echo "G01-INFO cmdline: $(cat /proc/cmdline)"
echo "G01-INFO cpu: $(sed -n 's/^model name[^:]*: //p' /proc/cpuinfo | head -1);" \
  "$(grep -m1 '^flags' /proc/cpuinfo | tr ' ' '\n' | grep -xE 'ssse3|sse4_1|sse4_2|avx|avx2|avx512f|bmi2|lzcnt|popcnt' | tr '\n' ' ')"
echo "G01-INFO mitigations: meltdown=$(cat /sys/devices/system/cpu/vulnerabilities/meltdown)," \
  "spectre_v2=$(cat /sys/devices/system/cpu/vulnerabilities/spectre_v2 | cut -c1-60)"

if [ -n "${CPU_MAX:-}" ]; then
  # A cgroup v2 CPU quota around the bench, like a container's CPU limit.
  mount -t cgroup2 none /sys/fs/cgroup
  echo +cpu > /sys/fs/cgroup/cgroup.subtree_control
  mkdir /sys/fs/cgroup/bench
  echo "$CPU_MAX" > /sys/fs/cgroup/bench/cpu.max
  echo $$ > /sys/fs/cgroup/bench/cgroup.procs
  echo "G01-INFO cgroup cpu.max: $(cat /sys/fs/cgroup/bench/cpu.max)"
fi

echo G01-BEGIN
cd /tmp
setpriv --reuid=65534 --regid=65534 --clear-groups \
  env AOC_BENCH=/g01/board-runner TMPDIR=/tmp \
  sh /g01/batch.sh /g01/input.txt "$ROUNDS" /g01/c/*.wasm
echo "G01-END $?"

echo 1 > /proc/sys/kernel/sysrq
echo b > /proc/sysrq-trigger
# Not reached; if it were, PID 1 exiting panics the kernel, and panic=1 reboots.
