#ifndef WINPASS_PASS_H
#define WINPASS_PASS_H

#include "compat.h"

#define WINPASS_VERSION "0.1.0-dev"
#define PASS_UPSTREAM_VERSION "1.7.4"

#define PASS_DEFAULT_CLIP_TIME 45
#define PASS_DEFAULT_GENERATED_LENGTH 25
#define PASS_DEFAULT_CHARACTER_SET "[:punct:][:alnum:]"
#define PASS_DEFAULT_CHARACTER_SET_NO_SYMBOLS "[:alnum:]"

/*
 * Runtime configuration loaded from the environment.
 * Field names follow the upstream pass man page where possible.
 */
typedef struct PassConfig {
    char program[64];
    char store_dir[PATH_MAX_WINPASS];
    char extensions_dir[PATH_MAX_WINPASS];
    char gpg_bin[PATH_MAX_WINPASS];
    char git_bin[PATH_MAX_WINPASS];
    char gpg_opts[1024];
    char password_store_key[512];
    char signing_key[512];
    char character_set[256];
    char character_set_no_symbols[256];
    char editor[PATH_MAX_WINPASS];
    int clip_time;
    int generated_length;
    int enable_extensions;
} PassConfig;

#endif
