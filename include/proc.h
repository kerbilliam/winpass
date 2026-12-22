#ifndef WINPASS_PROC_H
#define WINPASS_PROC_H

#include "pass.h"

typedef struct ProcIo {
    const void *stdin_data;
    size_t stdin_len;
    char **stdout_data; /* allocated by proc_run; caller frees */
    size_t *stdout_len;
    int capture_stdout;
    int inherit_stdio;
} ProcIo;

/*
 * Spawn argv[0] with argv[], without going through cmd.exe.
 * This is the only approved way to invoke gpg and git.
 */
int proc_run(const size_t argc, const char *const argv[], const ProcIo *io, int *exit_code);

/* Quote one argument using the Windows CreateProcess quoting rules. */
int proc_quote_arg(const char *arg, char *out, size_t out_len);

#endif
