#ifndef WINPASS_UTIL_H
#define WINPASS_UTIL_H

#include "pass.h"

void pass_die(const char *fmt, ...);
void pass_warn(const char *fmt, ...);
void pass_wipe(void *buf, size_t len);

char *pass_xstrdup(const char *s);
const char *pass_getenv_or(const char *name, const char *fallback);
int pass_env_true(const char *name);
int pass_parse_int(const char *s, int *out);

/* Prompt "[y/N]" on a terminal. Non-interactive stdin returns success. */
int pass_yesno(const char *prompt);

int pass_streq(const char *a, const char *b);
int pass_starts_with(const char *s, const char *prefix);

/* Heap UTF-16 copy of a UTF-8 string. Caller frees the result. */
wchar_t *utf8_to_wide(const char *utf8);

/* Convert a UTF-16 string into a caller-owned UTF-8 buffer. */
int wide_to_utf8(const wchar_t *wide, char *out, size_t out_len);

#endif
