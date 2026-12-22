#include "proc.h"

#include "util.h"

#include <stdio.h>
#include <string.h>
#include <stdbool.h>

int proc_quote_arg(const char *arg, char *out, size_t out_len)
{
    /*
     * TODO(piece 3): implement Windows CreateProcess quoting.
     * Rules of thumb:
     *   - wrap the argument in quotes if it contains space or tab
     *   - double backslashes that precede a quote
     *   - escape embedded quotes as \"
     */
    if (arg == NULL || out == NULL || out_len < 3) {
        return -1;
    }
    
    if (*arg == '\0') {
        *(out++) = '\"';
        *(out++) = '\"';
        *(out++) = '\0';
        return 2;
    }

    /* If arg contains spaces or double quotes, need to encase with double quotes.*/
    bool needs_quotes = false;
    const char *arg_ptr = arg;
    while (*arg_ptr != '\0') {
        if (*arg_ptr == ' ' || *arg_ptr == '\t' || *arg_ptr == '\"') {
            needs_quotes = true;
        }
        arg_ptr++;
    }
    
    if (!needs_quotes) {
        /* Write same string to out. */
        int n = snprintf(out, out_len, "%s", arg);
        if (n < 0 || (size_t)n >= out_len) {
            *out = '\0';
            return -1;
        }
        return n;
    }

    arg_ptr = arg;
    char *out_ptr = out;
    size_t written = 0;
    *(out_ptr++) = '\"'; written++; /* start quote */
    while (*arg_ptr != '\0') {
        size_t slashes = 0;

        while (*arg_ptr == '\\') {
            slashes++;
            arg_ptr++;
        }

        if (*arg_ptr == '\0') {
            if (written + (2 * slashes) > out_len - 2) {
                *out = '\0';
                return -1;
            }
            /* quoted argument ends here: write 2 * slashes */
            for (size_t i = 0; i < 2 * slashes; i++) {
                *(out_ptr++) = '\\'; written++;
            }
            break;
        }
        if (*arg_ptr == '\"') {
            if (written + (2 * slashes + 1) > out_len - 2) {
                *out = '\0';
                return -1;
            }
            /* literal quote: write 2 * slashes + 1, then " */
            for (size_t i = 0; i < 2 * slashes + 1; i++) {
                *(out_ptr++) = '\\'; written++;                
            }
            *(out_ptr++) = *(arg_ptr++); written++;
            continue;
        }

        /* ordinary character: write slashes unchanged, then the character */
        if (written + slashes + 1 > out_len - 2) {
            *out = '\0';
            return -1;
        }
        for (size_t i = 0; i < slashes; i++) {
            *(out_ptr++) = '\\'; written++;
        }
        *(out_ptr++) = *arg_ptr; written++;
        arg_ptr++;
    }
    *(out_ptr++) = '\"'; written++; /* end quote */
    *out_ptr = '\0';
    return written;
}

int proc_run(const size_t argc, const char *const argv[], const ProcIo *io, int *exit_code)
{
    /*
     * TODO(piece 3):
     *   1. Build a quoted command line from argv.
     *   2. Create stdin/stdout pipes when capturing or feeding data.
     *   3. Call CreateProcessA with lpApplicationName = NULL so PATH is searched,
     *      or resolve gpg.exe / git.exe yourself.
     *   4. Never pass the command line to cmd.exe or system().
     *   5. Wait for the child and return its exit code.
     */
    (void) argc;
    (void) argv;
    (void) io;
    if (exit_code != NULL) {
        *exit_code = 1;
    }
    pass_warn("proc_run is not implemented yet.");
    
    // if (argc < 1 || io == NULL || exit_code == NULL || argv == NULL || *argv == '\0') {
    //     return -1;
    // }
    // 
    // char command_line[PATH_MAX_WINPASS];
    // char arg_quoted[BUFSIZ];
    // char *cli_ptr = command_line;
    // 
    // for (size_t i = 0; i < argc; i++) {
    //     // get qutoed version
    //     int written = proc_quote_arg(argv[i], arg_quoted, sizeof(arg_quoted));
    //     if (written < 0 || written >= strlen(argv[i])) {
    //         fprintf(stderr, "error: converting command line arguments");
    //         return -1;
    //     }

    //     // cat to cli
    //     strncat(command_line, arg_quoted, sizeof(command_line));

    //     // add space, except at end

    // }
    // 

    // /*
    // Using example code from Microsoft
    // https://learn.microsoft.com/en-us/windows/win32/procthread/creating-processes
    // */
    // STARTUPINFO sinfo;
    // PROCESS_INFORMATION pi_struct;

    // ZeroMemory(&sinfo, sizeof(sinfo));
    // sinfo.cb = sizeof(sinfo);
    // ZeroMemory(&pi_struct, sizeof(pi_struct));
    // 
    //     // Start the child process. 
    // if( !CreateProcessW( NULL,   // No module name (use command line)
    //     argv[1],        // Command line
    //     NULL,           // Process handle not inheritable
    //     NULL,           // Thread handle not inheritable
    //     FALSE,          // Set handle inheritance to FALSE
    //     0,              // No creation flags
    //     NULL,           // Use parent's environment block
    //     NULL,           // Use parent's starting directory 
    //     &sinfo,            // Pointer to STARTUPINFO structure
    //     &pi_struct )           // Pointer to PROCESS_INFORMATION structure
    // ) 
    // {
    //     printf( "CreateProcess failed (%d).\n", GetLastError() );
    //     return;
    // }

    // // Wait until child process exits.
    // WaitForSingleObject( pi_struct.hProcess, INFINITE );

    // // Close process and thread handles. 
    // CloseHandle( pi_struct.hProcess );
    // CloseHandle( pi_struct.hThread );

    return -1;
}
