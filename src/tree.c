#include "tree.h"

#include "path.h"
#include "util.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define TREE_NAME_MAX 1044
#define TREE_MAX_DEPTH 256

typedef struct TreeEntry {
    char name[TREE_NAME_MAX];
    int is_dir;
    int is_reparse;
} TreeEntry;

static int entry_cmp(const void *a, const void *b)
{
    const TreeEntry *left = a;
    const TreeEntry *right = b;
    return strcmp(left->name, right->name);
}

static int should_skip_name(const wchar_t *name)
{
    if (name == NULL || name[0] == L'\0') {
        return 1;
    }

    /* Match `tree` without -a: hide dotfiles, including .git and .gpg-id. */
    return name[0] == L'.';
}

static void print_indentation(unsigned int depth, int is_last, const int *ancestor_last)
{
    unsigned int i;

    for (i = 0; i < depth; i++) {
        fputs(ancestor_last[i] ? "    " : "│   ", stdout);
    }

    fputs(is_last ? "└── " : "├── ", stdout);
}

static int collect_entries(const char *path, TreeEntry **entries_out, size_t *count_out)
{
    char path_query[PATH_MAX_WINPASS];
    wchar_t *wpath_query = NULL;
    WIN32_FIND_DATAW ffd;
    HANDLE hFind = INVALID_HANDLE_VALUE;
    TreeEntry *entries = NULL;
    size_t count = 0;
    size_t cap = 0;
    int rc = 1;

    *entries_out = NULL;
    *count_out = 0;

    if (pass_path_join(path_query, sizeof(path_query), path, "*") != 0) {
        fprintf(stderr, "Error: path is too long while listing the password store.\n");
        return 1;
    }

    wpath_query = utf8_to_wide(path_query);
    if (wpath_query == NULL) {
        fprintf(stderr, "Error: could not convert a store path to UTF-16.\n");
        return 1;
    }

    hFind = FindFirstFileW(wpath_query, &ffd);
    if (hFind == INVALID_HANDLE_VALUE) {
        DWORD err = GetLastError();
        free(wpath_query);
        if (err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND) {
            return 0;
        }
        fprintf(stderr, "Error: could not list '%s'.\n", path);
        return 1;
    }

    do {
        TreeEntry *grown;
        TreeEntry *entry;

        if (should_skip_name(ffd.cFileName)) {
            continue;
        }

        if (count == cap) {
            size_t new_cap = cap == 0 ? 16 : cap * 2;
            if (new_cap < cap) {
                fprintf(stderr, "Error: too many password store entries.\n");
                goto cleanup;
            }
            grown = realloc(entries, new_cap * sizeof(*entries));
            if (grown == NULL) {
                fprintf(stderr, "Error: out of memory.\n");
                goto cleanup;
            }
            entries = grown;
            cap = new_cap;
        }

        entry = &entries[count];
        memset(entry, 0, sizeof(*entry));
        if (wide_to_utf8(ffd.cFileName, entry->name, sizeof(entry->name)) != 0) {
            fprintf(stderr, "Error: could not convert a store filename to UTF-8.\n");
            goto cleanup;
        }

        entry->is_dir = (ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
        entry->is_reparse = (ffd.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        if (!entry->is_dir) {
            pass_trim_gpg_extension(entry->name);
        }
        count++;
    } while (FindNextFileW(hFind, &ffd));

    if (GetLastError() != ERROR_NO_MORE_FILES) {
        fprintf(stderr, "Error: directory listing failed for '%s'.\n", path);
        goto cleanup;
    }

    qsort(entries, count, sizeof(*entries), entry_cmp);
    *entries_out = entries;
    *count_out = count;
    entries = NULL;
    rc = 0;

cleanup:
    free(entries);
    free(wpath_query);
    if (hFind != INVALID_HANDLE_VALUE) {
        FindClose(hFind);
    }
    return rc;
}

static int walk(const char *path, unsigned int depth, int *ancestor_last)
{
    TreeEntry *entries = NULL;
    size_t count = 0;
    size_t i;
    int rc;

    if (path == NULL || path[0] == '\0' || ancestor_last == NULL) {
        return 1;
    }
    if (depth >= TREE_MAX_DEPTH) {
        fprintf(stderr, "Error: password store tree is too deep.\n");
        return 1;
    }

    rc = collect_entries(path, &entries, &count);
    if (rc != 0) {
        return rc;
    }

    for (i = 0; i < count; i++) {
        int is_last = i + 1 == count;
        char child[PATH_MAX_WINPASS];

        print_indentation(depth, is_last, ancestor_last);
        if (entries[i].is_dir) {
            printf("\x1b[01;34m%s\x1b[0m\n", entries[i].name);
            if (entries[i].is_reparse) {
                continue;
            }
            if (pass_path_join(child, sizeof(child), path, entries[i].name) != 0) {
                fprintf(stderr, "Error: path is too long while listing the password store.\n");
                free(entries);
                return 1;
            }
            ancestor_last[depth] = is_last;
            if (walk(child, depth + 1, ancestor_last) != 0) {
                free(entries);
                return 1;
            }
        } else {
            puts(entries[i].name);
        }
    }

    free(entries);
    return 0;
}

int tree(const char *path)
{
    int ancestor_last[TREE_MAX_DEPTH];

    if (path == NULL || path[0] == '\0') {
        fprintf(stderr, "Error: missing password store path.\n");
        return 1;
    }

    memset(ancestor_last, 0, sizeof(ancestor_last));
    return walk(path, 0, ancestor_last);
}
