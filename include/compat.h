#ifndef WINPASS_COMPAT_H
#define WINPASS_COMPAT_H

/*
 * Small compiler/OS shims so the same C11 sources build with
 * MSYS2 UCRT64 gcc and MSVC cl.
 */

#ifdef _MSC_VER
#define _CRT_SECURE_NO_WARNINGS
#endif

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif

#include <windows.h>

#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef PATH_MAX_WINPASS
#define PATH_MAX_WINPASS 4096
#endif

#ifdef _MSC_VER
#define pass_strdup _strdup
#else
#define pass_strdup strdup
#endif

#endif
