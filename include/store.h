#ifndef WINPASS_STORE_H
#define WINPASS_STORE_H

#include "pass.h"

int store_require_initialized(const PassConfig *cfg);
int store_list(const PassConfig *cfg, const char *subfolder);
int store_find(const PassConfig *cfg, int argc, char **argv);

/* Walk from the entry directory up to the store root looking for .gpg-id. */
int store_gpg_id_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len);

#endif
