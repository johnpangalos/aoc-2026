/*
 * QEMU TCG plugin (API v1, QEMU 7.2): counts the guest instructions the main
 * thread executes inside each of the board runner's timed windows. The runner
 * reads CLOCK_THREAD_CPUTIME_ID right before and right after each piece of
 * timed work (instantiate, then `_start`, for every sample), and qemu-user
 * gives an x86-64 guest no vDSO, so each read is a clock_gettime syscall:
 * the first opens a window, the next closes it. Prints one line per window
 * on stderr: "insn-window <instructions>".
 */
#include <stdio.h>
#include <qemu-plugin.h>

QEMU_PLUGIN_EXPORT int qemu_plugin_version = QEMU_PLUGIN_VERSION;

#define SYS_CLOCK_GETTIME 228 /* x86-64 */
#define THREAD_CPUTIME 3

/* Only touched from vCPU 0 (the main thread). */
static uint64_t count, opened;
static bool open;

static void insn_exec(unsigned int vcpu, void *userdata)
{
    if (vcpu == 0) {
        count++;
    }
}

static void tb_trans(qemu_plugin_id_t id, struct qemu_plugin_tb *tb)
{
    size_t n = qemu_plugin_tb_n_insns(tb);
    for (size_t i = 0; i < n; i++) {
        qemu_plugin_register_vcpu_insn_exec_cb(qemu_plugin_tb_get_insn(tb, i), insn_exec,
                                               QEMU_PLUGIN_CB_NO_REGS, NULL);
    }
}

static void syscall(qemu_plugin_id_t id, unsigned int vcpu, int64_t num, uint64_t a1, uint64_t a2,
                    uint64_t a3, uint64_t a4, uint64_t a5, uint64_t a6, uint64_t a7, uint64_t a8)
{
    if (vcpu != 0 || num != SYS_CLOCK_GETTIME || a1 != THREAD_CPUTIME) {
        return;
    }
    if (open) {
        fprintf(stderr, "insn-window %" PRIu64 "\n", count - opened);
    }
    opened = count;
    open = !open;
}

QEMU_PLUGIN_EXPORT int qemu_plugin_install(qemu_plugin_id_t id, const qemu_info_t *info, int argc,
                                           char **argv)
{
    qemu_plugin_register_vcpu_tb_trans_cb(id, tb_trans);
    qemu_plugin_register_vcpu_syscall_cb(id, syscall);
    return 0;
}
