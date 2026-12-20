#include "cmd.h"
#include "config.h"
#include "util.h"

#include <stdio.h>

int main(int argc, char **argv)
{
    SetConsoleOutputCP(CP_UTF8);
    SetConsoleCP(CP_UTF8);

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
