#include "cmd.h"
#include "config.h"
#include "util.h"

#include <stdio.h>

static void enable_console_vt(DWORD std_handle)
{
    HANDLE handle = GetStdHandle(std_handle);
    DWORD mode;

    if (handle == INVALID_HANDLE_VALUE || handle == NULL) {
        return;
    }
    if (!GetConsoleMode(handle, &mode)) {
        /* stdout/stderr is redirected to a file or pipe */
        return;
    }

    SetConsoleMode(handle, mode | ENABLE_PROCESSED_OUTPUT |
                                  ENABLE_VIRTUAL_TERMINAL_PROCESSING);
}

int main(int argc, char **argv)
{
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);
    enable_console_vt(STD_OUTPUT_HANDLE);
    enable_console_vt(STD_ERROR_HANDLE);

    PassConfig cfg;
    int rc;

    if (argv == NULL || argc < 1) {
        pass_die("Error: missing program arguments.");
    }
    if (pass_config_load(&cfg, argv[0]) != 0) {
        pass_die("Error: failed to load configuration.");
    }

    rc = cmd_dispatch(&cfg, argc, argv);
    return rc;
}
