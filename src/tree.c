#include "util.h"
#include "path.h"

#include "tree.h"

static void print_indentation(unsigned int level, int end, int last)
{
    char *stem = "├";
    if (end != 0) {
        stem = "└";
    }
    
    char *root = "│";
    if (last != 0) {
        root = " ";
    }
    
    for (unsigned int i = 0; i < level; i++) {
        printf("%s   ", root);
    }
    
    printf("%s── ", stem);
}

static int walk(const char *path, unsigned int depth)
{
    char path_query[PATH_MAX_WINPASS];
    char fname[BUFSIZ];

	WIN32_FIND_DATAW ffd;
	WIN32_FIND_DATAW next_ffd;
	HANDLE hFind = INVALID_HANDLE_VALUE;

    if (pass_path_join(path_query, sizeof(path_query), path, "*") != 0) {
        fprintf(stderr, "[LIST] Failed joining paths.\n");
        return 1;
    }

    // assume this will always return '.'
    wchar_t *wpath_query = utf8_to_wide(path_query);
    if (wpath_query == NULL) {
        fprintf(stderr, "[LIST] Failed to convert utf8 to wide.\n");
        return 1;
    }
	hFind = FindFirstFileW(wpath_query, &ffd);

	if (INVALID_HANDLE_VALUE == hFind) {
		fprintf(stderr, "[LIST] FindFirstFile - INVALID_HANDLE_VALUE.\n");
		free(wpath_query);
        FindClose(hFind);
        return 1;
	}
    
    BOOL current = TRUE;
    while (current) {
        BOOL next_exists = FindNextFileW(hFind, &next_ffd);
        
        if (ffd.cFileName[0] == L'.') {
            if (!next_exists) {
                break;
            }
            
            ffd = next_ffd;
            continue;
        }
        
        print_indentation(depth, next_exists ? 0 : 1, 0); // last always 0 for now
        
        // convert to utf8
        int n = WideCharToMultiByte(
            CP_UTF8,
            0,
            ffd.cFileName,
            -1,
            fname,
            (int)sizeof(fname),
            NULL,
            NULL
        );
	    if (n <= 0) {
	    	fname[0] = '\0';
	    } else {
	    	fname[sizeof(fname) - 1] = '\0';
	    }

        if (ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) {
            printf("\x1b[01;34m%s\x1b[0m\n", fname); // print in bright blue            
            
            if (pass_path_join(path_query, sizeof(path_query), path, fname) != 0) {
                fprintf(stderr, "[LIST] Failed joining paths.\n");
		        free(wpath_query);
                FindClose(hFind);
                return 1;
            }
            walk(path_query, depth + 1);
        } else {
            pass_trim_extension(fname);
            puts(fname);
        }
        
        ffd = next_ffd;
        current = next_exists;
    }
    
    free(wpath_query);
    FindClose(hFind);
    return 0;
}

int tree(const char *path)
{
    return walk(path, 0);
}
