#ifndef WINPASS_PATH_H
#define WINPASS_PATH_H

#include "pass.h"

/* Reject pass names that contain ".." path segments. */
void pass_check_sneaky_paths(int argc, char **argv);

/* Convert a pass name such as "Email/example.com" into a store file path. */
int pass_entry_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len);

/* Convert a pass name into a store directory path. */
int pass_dir_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len);

int pass_path_join(char *out, size_t out_len, const char *a, const char *b);
void pass_path_normalize(char *path);
int pass_mkdir_p(const char *path);
int pass_file_exists(const char *path);
int pass_dir_exists(const char *path);

/* Remove a trailing .gpg suffix, matching upstream pass listing. */
void pass_trim_gpg_extension(char *path);

#endif
