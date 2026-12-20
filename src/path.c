#include "path.h"

#include "util.h"

#include <stdio.h>
#include <string.h>

void pass_path_normalize(char *path)
{
    size_t i = 0;

    if (path == NULL) {
        return;
    }

    while (path[i] != '\0') {
        if (path[i] == '/') {
            path[i] = '\\';
        }
        i++;
    }

    /* Drop a trailing slash, except for a drive root such as C:\ */
    while (i > 3 && (path[i - 1] == '\\' || path[i - 1] == '/')) {
        path[i - 1] = '\0';
        i--;
    }
}

int pass_path_join(char *out, size_t out_len, const char *a, const char *b)
{
    size_t a_len;
    int needs_sep;
    int written;

    if (out == NULL || out_len == 0 || a == NULL || b == NULL) {
        return -1;
    }

    a_len = strlen(a);
    needs_sep = a_len > 0 && a[a_len - 1] != '\\' && a[a_len - 1] != '/';

    written = snprintf(out, out_len, needs_sep ? "%s\\%s" : "%s%s", a, b);
    if (written < 0 || (size_t)written >= out_len) {
        out[0] = '\0';
        return -1;
    }

    pass_path_normalize(out);
    return 0;
}

static int has_dotdot_segment(const char *path)
{
    const char *p = path;

    if (path == NULL) {
        return 0;
    }

    while (*p != '\0') {
        const char *start = p;
        size_t len;

        while (*p != '\0' && *p != '/' && *p != '\\') {
            p++;
        }
        len = (size_t)(p - start);
        if (len == 2 && start[0] == '.' && start[1] == '.') {
            return 1;
        }
        if (*p != '\0') {
            p++;
        }
    }
    return 0;
}

void pass_check_sneaky_paths(int argc, char **argv)
{
    int i;

    if (argc <= 0 || argv == NULL) {
        return;
    }

    for (i = 0; i < argc; i++) {
        if (has_dotdot_segment(argv[i])) {
            pass_die("Error: You've attempted to pass a sneaky path to pass. Go home.");
        }
    }
}

static int pass_name_to_path(const PassConfig *cfg, const char *pass_name,
                             const char *suffix, char *out, size_t out_len)
{
    char relative[PATH_MAX_WINPASS];
    int written;

    if (cfg == NULL || out == NULL || out_len == 0) {
        return -1;
    }

    if (pass_name == NULL || pass_name[0] == '\0') {
        written = snprintf(out, out_len, "%s", cfg->store_dir);
        if (written < 0 || (size_t)written >= out_len) {
            return -1;
        }
        pass_path_normalize(out);
        return 0;
    }

    written = snprintf(relative, sizeof(relative), "%s%s",
                       pass_name, suffix != NULL ? suffix : "");
    if (written < 0 || (size_t)written >= sizeof(relative)) {
        return -1;
    }
    pass_path_normalize(relative);
    return pass_path_join(out, out_len, cfg->store_dir, relative);
}

int pass_entry_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len)
{
    return pass_name_to_path(cfg, pass_name, ".gpg", out, out_len);
}

int pass_dir_path(const PassConfig *cfg, const char *pass_name, char *out, size_t out_len)
{
    return pass_name_to_path(cfg, pass_name, "", out, out_len);
}

static DWORD path_attributes(const char *path)
{
    wchar_t *pathw;
    DWORD attr;

    if (path == NULL || path[0] == '\0') {
        return INVALID_FILE_ATTRIBUTES;
    }

    pathw = utf8_to_wide(path);
    if (pathw == NULL) {
        return INVALID_FILE_ATTRIBUTES;
    }

    attr = GetFileAttributesW(pathw);
    free(pathw);
    return attr;
}

static int create_directory_utf8(const char *path)
{
    wchar_t *pathw;
    BOOL ok;
    DWORD err;

    pathw = utf8_to_wide(path);
    if (pathw == NULL) {
        return -1;
    }

    ok = CreateDirectoryW(pathw, NULL);
    err = GetLastError();
    free(pathw);

    if (!ok && err != ERROR_ALREADY_EXISTS) {
        return -1;
    }
    return 0;
}

int pass_mkdir_p(const char *path)
{
    char tmp[PATH_MAX_WINPASS];
    size_t i;
    size_t len;
    int written;

    if (path == NULL || path[0] == '\0') {
        return -1;
    }

    written = snprintf(tmp, sizeof(tmp), "%s", path);
    if (written < 0 || (size_t)written >= sizeof(tmp)) {
        return -1;
    }
    pass_path_normalize(tmp);
    len = strlen(tmp);

    for (i = 0; i < len; i++) {
        if (tmp[i] == '\\' && i > 2) {
            tmp[i] = '\0';
            if (!pass_dir_exists(tmp) && create_directory_utf8(tmp) != 0) {
                return -1;
            }
            tmp[i] = '\\';
        }
    }

    if (!pass_dir_exists(tmp) && create_directory_utf8(tmp) != 0) {
        return -1;
    }
    return 0;
}

int pass_file_exists(const char *path)
{
    DWORD attr = path_attributes(path);
    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) == 0;
}

int pass_dir_exists(const char *path)
{
    DWORD attr = path_attributes(path);
    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) != 0;
}

void pass_trim_gpg_extension(char *path)
{
    size_t n;

    if (path == NULL) {
        return;
    }

    n = strlen(path);
    if (n >= 4 && _stricmp(path + n - 4, ".gpg") == 0) {
        path[n - 4] = '\0';
    }
}
