#ifndef WINPASS_GITOPS_H
#define WINPASS_GITOPS_H

#include "pass.h"

int git_is_repo(const PassConfig *cfg, const char *start_path, char *repo_out, size_t repo_out_len);
int git_add_and_commit(const PassConfig *cfg, const char *path, const char *message);
int git_passthrough(const PassConfig *cfg, int argc, char **argv);

#endif
