#include "store.h"

#include "path.h"
#include "util.h"

int store_require_initialized(const PassConfig *cfg)
{
    char gpg_id[PATH_MAX_WINPASS];

    if (pass_path_join(gpg_id, sizeof(gpg_id), cfg->store_dir, ".gpg-id") != 0) {
        pass_die("Error: password store path is too long.");
    }
    if (!pass_file_exists(gpg_id)) {
        pass_die("Error: You must run:\n    %s init your-gpg-id\nbefore you may use the password store.",
                 cfg->program);
    }
    return 0;
}

int store_list(const PassConfig *cfg, const char *subfolder)
{
    /* TODO(piece 2): walk the directory tree and print a tree-like listing. */
    (void)cfg;
    (void)subfolder;
    pass_warn("store_list is not implemented yet.");
    return 1;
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
