#include "config.h"

#include "path.h"
#include "util.h"

#include <stdio.h>
#include <string.h>

static int copy_checked(char *dst, size_t dst_len, const char *src)
{
    int written;

    if (dst == NULL || dst_len == 0) {
        return -1;
    }
    if (src == NULL) {
        dst[0] = '\0';
        return 0;
    }

    written = snprintf(dst, dst_len, "%s", src);
    if (written < 0 || (size_t)written >= dst_len) {
        dst[0] = '\0';
        return -1;
    }
    return 0;
}

static void program_name_from_argv0(char *dst, size_t dst_len, const char *argv0)
{
    const char *base = argv0;
    const char *slash;
    const char *bslash;

    if (argv0 == NULL || argv0[0] == '\0') {
        copy_checked(dst, dst_len, "pass");
        return;
    }

    slash = strrchr(argv0, '/');
    bslash = strrchr(argv0, '\\');
    if (slash != NULL && (bslash == NULL || slash > bslash)) {
        base = slash + 1;
    } else if (bslash != NULL) {
        base = bslash + 1;
    }

    if (copy_checked(dst, dst_len, base) != 0) {
        copy_checked(dst, dst_len, "pass");
    }
    if (dst_len > 4) {
        size_t n = strlen(dst);
        if (n > 4 && _strnicmp(dst + n - 4, ".exe", 4) == 0) {
            dst[n - 4] = '\0';
        }
    }
}

static void default_store_dir(char *out, size_t out_len)
{
    const char *override = getenv("PASSWORD_STORE_DIR");
    const char *home;

    if (override != NULL && override[0] != '\0') {
        if (copy_checked(out, out_len, override) != 0) {
            pass_die("Error: PASSWORD_STORE_DIR is too long.");
        }
        pass_path_normalize(out);
        return;
    }

    home = getenv("USERPROFILE");
    if (home == NULL || home[0] == '\0') {
        home = getenv("HOME");
    }
    if (home == NULL || home[0] == '\0') {
        pass_die("Error: USERPROFILE is not set; cannot locate the password store.");
    }

    if (pass_path_join(out, out_len, home, ".password-store") != 0) {
        pass_die("Error: password store path is too long.");
    }
}

int pass_config_load(PassConfig *cfg, const char *argv0)
{
    const char *clip_time;
    const char *generated_length;
    const char *extensions_override;

    if (cfg == NULL) {
        return -1;
    }

    memset(cfg, 0, sizeof(*cfg));
    program_name_from_argv0(cfg->program, sizeof(cfg->program), argv0);
    default_store_dir(cfg->store_dir, sizeof(cfg->store_dir));

    extensions_override = getenv("PASSWORD_STORE_EXTENSIONS_DIR");
    if (extensions_override != NULL && extensions_override[0] != '\0') {
        if (copy_checked(cfg->extensions_dir, sizeof(cfg->extensions_dir), extensions_override) != 0) {
            pass_die("Error: PASSWORD_STORE_EXTENSIONS_DIR is too long.");
        }
        pass_path_normalize(cfg->extensions_dir);
    } else if (pass_path_join(cfg->extensions_dir, sizeof(cfg->extensions_dir),
                              cfg->store_dir, ".extensions") != 0) {
        pass_die("Error: extensions path is too long.");
    }

    if (copy_checked(cfg->gpg_bin, sizeof(cfg->gpg_bin), pass_getenv_or("PASSWORD_STORE_GPG", "gpg")) != 0 ||
        copy_checked(cfg->git_bin, sizeof(cfg->git_bin), pass_getenv_or("PASSWORD_STORE_GIT_BIN", "git")) != 0 ||
        copy_checked(cfg->gpg_opts, sizeof(cfg->gpg_opts), pass_getenv_or("PASSWORD_STORE_GPG_OPTS", "")) != 0 ||
        copy_checked(cfg->password_store_key, sizeof(cfg->password_store_key),
                     pass_getenv_or("PASSWORD_STORE_KEY", "")) != 0 ||
        copy_checked(cfg->signing_key, sizeof(cfg->signing_key),
                     pass_getenv_or("PASSWORD_STORE_SIGNING_KEY", "")) != 0 ||
        copy_checked(cfg->character_set, sizeof(cfg->character_set),
                     pass_getenv_or("PASSWORD_STORE_CHARACTER_SET", PASS_DEFAULT_CHARACTER_SET)) != 0 ||
        copy_checked(cfg->character_set_no_symbols, sizeof(cfg->character_set_no_symbols),
                     pass_getenv_or("PASSWORD_STORE_CHARACTER_SET_NO_SYMBOLS",
                                    PASS_DEFAULT_CHARACTER_SET_NO_SYMBOLS)) != 0 ||
        copy_checked(cfg->editor, sizeof(cfg->editor), pass_getenv_or("EDITOR", "notepad")) != 0) {
        pass_die("Error: a password store environment variable is too long.");
    }

    cfg->clip_time = PASS_DEFAULT_CLIP_TIME;
    clip_time = getenv("PASSWORD_STORE_CLIP_TIME");
    if (clip_time != NULL && clip_time[0] != '\0' &&
        pass_parse_int(clip_time, &cfg->clip_time) != 0) {
        pass_die("Error: PASSWORD_STORE_CLIP_TIME must be a non-negative integer.");
    }

    cfg->generated_length = PASS_DEFAULT_GENERATED_LENGTH;
    generated_length = getenv("PASSWORD_STORE_GENERATED_LENGTH");
    if (generated_length != NULL && generated_length[0] != '\0' &&
        pass_parse_int(generated_length, &cfg->generated_length) != 0) {
        pass_die("Error: PASSWORD_STORE_GENERATED_LENGTH must be a positive integer.");
    }
    if (cfg->generated_length <= 0) {
        pass_die("Error: PASSWORD_STORE_GENERATED_LENGTH must be a positive integer.");
    }

    cfg->enable_extensions = pass_env_true("PASSWORD_STORE_ENABLE_EXTENSIONS");
    return 0;
}
