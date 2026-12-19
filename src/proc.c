#include "proc.h"

#include "util.h"

#include <stdio.h>
#include <string.h>

int proc_quote_arg(const char *arg, char *out, size_t out_len)
{
    /*
     * TODO(piece 3): implement Windows CreateProcess quoting.
     * Rules of thumb:
     *   - wrap the argument in quotes if it contains space or tab
     *   - double backslashes that precede a quote
     *   - escape embedded quotes as \"
     */
    (void)arg;
    (void)out;
    (void)out_len;
    return -1;
}

int proc_run(char *const argv[], const ProcIo *io, int *exit_code)
{
    /*
     * TODO(piece 3):
     *   1. Build a quoted command line from argv.
     *   2. Create stdin/stdout pipes when capturing or feeding data.
     *   3. Call CreateProcessA with lpApplicationName = NULL so PATH is searched,
     *      or resolve gpg.exe / git.exe yourself.
     *   4. Never pass the command line to cmd.exe or system().
     *   5. Wait for the child and return its exit code.
     */
    (void)argv;
    (void)io;
    if (exit_code != NULL) {
        *exit_code = 1;
    }
    pass_warn("proc_run is not implemented yet.");
    return -1;
}
