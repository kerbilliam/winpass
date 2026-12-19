#ifndef WINPASS_GPG_H
#define WINPASS_GPG_H

#include "pass.h"

int gpg_decrypt_file(const PassConfig *cfg, const char *gpg_path, char **plain, size_t *plain_len);
int gpg_encrypt_to_file(const PassConfig *cfg, const char *pass_name,
                        const void *plain, size_t plain_len, const char *out_path);
int gpg_load_recipients(const PassConfig *cfg, const char *pass_name,
                        char recipients[][256], size_t max_recipients, size_t *count);

#endif
