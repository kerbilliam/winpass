#include "gitops.h"

#include "util.h"

int git_is_repo(const PassConfig *cfg, const char *start_path, char *repo_out, size_t repo_out_len)
{
    /* TODO(piece 8): walk upward looking for .git, matching upstream set_git(). */
    (void)cfg;
    (void)start_path;
    (void)repo_out;
    (void)repo_out_len;
    return 0;
}

int git_add_and_commit(const PassConfig *cfg, const char *path, const char *message)
{
    /* TODO(piece 8): git add, then commit if the path actually changed. */
    (void)cfg;
    (void)path;
    (void)message;
    return 0;
}

int git_passthrough(const PassConfig *cfg, int argc, char **argv)
{
    /* TODO(piece 8): git -C <store> <args>, with special handling for git init. */
    (void)cfg;
    (void)argc;
    (void)argv;
    pass_warn("git_passthrough is not implemented yet.");
    return 1;
}
