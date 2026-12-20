#include "store.h"

#include "path.h"
#include "tree.h"
#include "util.h"

#include <stdio.h>
#include <string.h>

int store_require_initialized(const PassConfig *cfg)
{
    char gpg_id[PATH_MAX_WINPASS];

    if (cfg == NULL) {
        pass_die("Error: missing password store configuration.");
    }
    if (pass_path_join(gpg_id, sizeof(gpg_id), cfg->store_dir, ".gpg-id") != 0) {
        pass_die("Error: password store path is too long.");
    }
    if (!pass_file_exists(gpg_id)) {
        pass_die("Error: You must run:\n    %s init your-gpg-id\nbefore you may use the password store.",
                 cfg->program);
    }
    return 0;
}

static void print_list_header(const char *subfolder)
{
    char header[PATH_MAX_WINPASS];
    size_t n;

    if (subfolder == NULL || subfolder[0] == '\0') {
        puts("Password Store");
        return;
    }

    snprintf(header, sizeof(header), "%s", subfolder);
    n = strlen(header);
    while (n > 0 && (header[n - 1] == '/' || header[n - 1] == '\\')) {
        header[n - 1] = '\0';
        n--;
    }
    puts(header[0] != '\0' ? header : "Password Store");
}

int store_list(const PassConfig *cfg, const char *subfolder)
{
    char tree_root[PATH_MAX_WINPASS];

    if (cfg == NULL) {
        pass_die("Error: missing password store configuration.");
    }

    if (pass_dir_path(cfg, subfolder, tree_root, sizeof(tree_root)) != 0) {
        pass_die("Error: password store path is too long.");
    }

    if (!pass_dir_exists(tree_root)) {
        if (subfolder == NULL || subfolder[0] == '\0') {
            pass_die("Error: password store is empty. Try \"%s init\".", cfg->program);
        }
        pass_die("Error: %s is not in the password store.", subfolder);
    }

    print_list_header(subfolder);
    return tree(tree_root);
}

int store_find(const PassConfig *cfg, int argc, char **argv)
{
    /* TODO(piece 2): match entry names against the given search terms. */
    (void)cfg;
    (void)argc;
    (void)argv;
    pass_warn("store_find is not implemented yet.");
    return 1;
}

int store_gpg_id_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len)
{
    /*
     * TODO(piece 6): start at the entry directory and walk upward until a
     * .gpg-id file is found, stopping at cfg->store_dir.
     */
    (void)cfg;
    (void)pass_name;
    (void)out;
    (void)out_len;
    return -1;
}
