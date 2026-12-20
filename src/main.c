#include "cmd.h"
#include "config.h"
#include "util.h"

#include <stdio.h>

int main(int argc, char **argv)
{
    SetConsoleOutputCP(CP_UTF8);
    
    PassConfig cfg;
    int rc;

    if (pass_config_load(&cfg, argc > 0 ? argv[0] : "pass") != 0) {
        pass_die("Error: failed to load configuration.");
    }

    rc = cmd_dispatch(&cfg, argc, argv);
    return rc;
}
