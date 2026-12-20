#include "util.h"

#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void pass_die(const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    va_end(ap);
    fputc('\n', stderr);
    exit(1);
}

void pass_warn(const char *fmt, ...)
{
    va_list ap;

    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    va_end(ap);
    fputc('\n', stderr);
}

void pass_wipe(void *buf, size_t len)
{
    if (buf != NULL && len > 0) {
        SecureZeroMemory(buf, len);
    }
}

char *pass_xstrdup(const char *s)
{
    char *copy;

    if (s == NULL) {
        return NULL;
    }

    copy = pass_strdup(s);
    if (copy == NULL) {
        pass_die("Error: out of memory.");
    }
    return copy;
}

const char *pass_getenv_or(const char *name, const char *fallback)
{
    const char *value = getenv(name);

    if (value == NULL || value[0] == '\0') {
        return fallback;
    }
    return value;
}

int pass_env_true(const char *name)
{
    const char *value = getenv(name);
    return value != NULL && pass_streq(value, "true");
}

int pass_parse_int(const char *s, int *out)
{
    char *end = NULL;
    long value;

    if (s == NULL || out == NULL || s[0] == '\0') {
        return -1;
    }

    value = strtol(s, &end, 10);
    if (end == s || *end != '\0' || value < 0 || value > 1000000L) {
        return -1;
    }

    *out = (int)value;
    return 0;
}

int pass_yesno(const char *prompt)
{
    char response[16];
    DWORD mode;
    HANDLE stdin_handle = GetStdHandle(STD_INPUT_HANDLE);

    if (stdin_handle == INVALID_HANDLE_VALUE ||
        !GetConsoleMode(stdin_handle, &mode)) {
        return 1;
    }

    if (prompt == NULL) {
        prompt = "Continue?";
    }

    fprintf(stderr, "%s [y/N] ", prompt);
    if (fgets(response, sizeof(response), stdin) == NULL) {
        return 0;
    }

    return response[0] == 'y' || response[0] == 'Y';
}

int pass_streq(const char *a, const char *b)
{
    if (a == NULL || b == NULL) {
        return a == b;
    }
    return strcmp(a, b) == 0;
}

int pass_starts_with(const char *s, const char *prefix)
{
    size_t n;

    if (s == NULL || prefix == NULL) {
        return 0;
    }

    n = strlen(prefix);
    return strncmp(s, prefix, n) == 0;
}

/* UTF-8 -> UTF-16. Caller frees the returned buffer. */
wchar_t *utf8_to_wide(const char *utf8)
{
    int n;
    wchar_t *wide;

    if (utf8 == NULL) {
        return NULL;
    }

    n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, utf8, -1, NULL, 0);
    if (n <= 0) {
        return NULL;
    }

    wide = malloc((size_t)n * sizeof(wchar_t));
    if (wide == NULL) {
        return NULL;
    }

    if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, utf8, -1, wide, n) <= 0) {
        free(wide);
        return NULL;
    }
    return wide;
}

int wide_to_utf8(const wchar_t *wide, char *out, size_t out_len)
{
    int n;

    if (wide == NULL || out == NULL || out_len == 0 || out_len > (size_t)INT_MAX) {
        return -1;
    }

    n = WideCharToMultiByte(CP_UTF8, 0, wide, -1, out, (int)out_len, NULL, NULL);
    if (n <= 0) {
        out[0] = '\0';
        return -1;
    }

    out[out_len - 1] = '\0';
    return 0;
}