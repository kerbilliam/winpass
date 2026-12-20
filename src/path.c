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

    if (out == NULL || out_len == 0 || a == NULL || b == NULL) {
        return -1;
    }

    a_len = strlen(a);
    needs_sep = a_len > 0 && a[a_len - 1] != '\\' && a[a_len - 1] != '/';

    if (snprintf(out, out_len, needs_sep ? "%s\\%s" : "%s%s", a, b) >= (int)out_len) {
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

    if (cfg == NULL || out == NULL) {
        return -1;
    }

    if (pass_name == NULL || pass_name[0] == '\0') {
        return snprintf(out, out_len, "%s", cfg->store_dir) >= (int)out_len ? -1 : 0;
    }

    snprintf(relative, sizeof(relative), "%s%s", pass_name, suffix != NULL ? suffix : "");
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

int pass_mkdir_p(const char *path)
{
    char tmp[PATH_MAX_WINPASS];
    size_t i;
    size_t len;

    if (path == NULL || path[0] == '\0') {
        return -1;
    }

    snprintf(tmp, sizeof(tmp), "%s", path);
    pass_path_normalize(tmp);
    len = strlen(tmp);

    for (i = 0; i < len; i++) {
        if (tmp[i] == '\\' && i > 2) {
            tmp[i] = '\0';
            if (!pass_dir_exists(tmp) && !CreateDirectoryA(tmp, NULL) &&
                GetLastError() != ERROR_ALREADY_EXISTS) {
                return -1;
            }
            tmp[i] = '\\';
        }
    }

    if (!pass_dir_exists(tmp) && !CreateDirectoryA(tmp, NULL) &&
        GetLastError() != ERROR_ALREADY_EXISTS) {
        return -1;
    }
    return 0;
}

int pass_file_exists(const char *path)
{
    DWORD attr;

    if (path == NULL) {
        return 0;
    }
    
    wchar_t *pathw = utf8_to_wide(path);
    attr = GetFileAttributesW(pathw);

    free(pathw);

    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) == 0;
}

int pass_dir_exists(const char *path)
{
    DWORD attr;

    if (path == NULL) {
        return 0;
    }
    
    wchar_t *pathw = utf8_to_wide(path);
    attr = GetFileAttributesW(pathw);
    
    free(pathw);

    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) != 0;
}

void pass_trim_extension(char *path)
{
    if (path == NULL || path[0] == '\0') {
        return;
    }

    for (int i = strlen(path) - 1; i >= 0; i--) {
        if (path[i] == '.') {
            path[i] = '\0';
            return;
        }
    }
}