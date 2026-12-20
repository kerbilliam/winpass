#include "cmd.h"

#include "path.h"
#include "util.h"

#include "store.h"

#include <stdio.h>
#include <string.h>

static int cmd_not_implemented(PassConfig *cfg, const char *command)
{
    fprintf(stderr,
            "%s: '%s' is not implemented yet.\n"
            "See README.md for the implementation order.\n",
            cfg->program, command);
    return 1;
}

int cmd_version(PassConfig *cfg, int argc, char **argv)
{
    (void)cfg;
    (void)argc;
    (void)argv;

    printf("============================================\n");
    printf("= pass: the standard unix password manager =\n");
    printf("=                                          =\n");
    printf("=     winpass %-8s  (compat %s)     =\n", WINPASS_VERSION, PASS_UPSTREAM_VERSION);
    printf("=                                          =\n");
    printf("=     Windows C port of password-store     =\n");
    printf("============================================\n");
    return 0;
}

int cmd_help(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;

    cmd_version(cfg, 0, NULL);
    printf("\n");
    printf("Usage:\n");
    printf("    %s init [--path=subfolder,-p subfolder] gpg-id...\n", cfg->program);
    printf("        Initialize new password storage and use gpg-id for encryption.\n");
    printf("    %s [ls] [subfolder]\n", cfg->program);
    printf("        List passwords.\n");
    printf("    %s find pass-names...\n", cfg->program);
    printf("        List passwords that match pass-names.\n");
    printf("    %s [show] [--clip[=line-number],-c[line-number]] pass-name\n", cfg->program);
    printf("        Show existing password and optionally put it on the clipboard.\n");
    printf("    %s grep [GREPOPTIONS] search-string\n", cfg->program);
    printf("        Search decrypted password files for search-string.\n");
    printf("    %s insert [--echo,-e | --multiline,-m] [--force,-f] pass-name\n", cfg->program);
    printf("        Insert a new password.\n");
    printf("    %s edit pass-name\n", cfg->program);
    printf("        Edit a password using %s.\n", cfg->editor);
    printf("    %s generate [--no-symbols,-n] [--clip,-c] [--in-place,-i | --force,-f] pass-name [pass-length]\n",
           cfg->program);
    printf("        Generate a new password.\n");
    printf("    %s rm [--recursive,-r] [--force,-f] pass-name\n", cfg->program);
    printf("        Remove an existing password or directory.\n");
    printf("    %s mv [--force,-f] old-path new-path\n", cfg->program);
    printf("        Rename or move a password or directory.\n");
    printf("    %s cp [--force,-f] old-path new-path\n", cfg->program);
    printf("        Copy a password or directory.\n");
    printf("    %s git git-command-args...\n", cfg->program);
    printf("        Run git inside the password store.\n");
    printf("    %s help\n", cfg->program);
    printf("        Show this text.\n");
    printf("    %s version\n", cfg->program);
    printf("        Show version information.\n");
    return 0;
}

int cmd_init(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "init");
}

int cmd_show(PassConfig *cfg, int argc, char **argv)
{
    const char *pass_name = NULL;
    char entry_path[PATH_MAX_WINPASS];
    char dir_path[PATH_MAX_WINPASS];

    if (cfg == NULL) {
        return 1;
    }

    pass_check_sneaky_paths(argc, argv);
    if (argc > 0 && argv != NULL) {
        pass_name = argv[0];
    }

    if (pass_name == NULL || pass_name[0] == '\0') {
        return store_list(cfg, NULL);
    }

    if (pass_entry_path(cfg, pass_name, entry_path, sizeof(entry_path)) != 0 ||
        pass_dir_path(cfg, pass_name, dir_path, sizeof(dir_path)) != 0) {
        pass_die("Error: password store path is too long.");
    }

    if (pass_file_exists(entry_path)) {
        return cmd_not_implemented(cfg, "show");
    }
    if (pass_dir_exists(dir_path)) {
        return store_list(cfg, pass_name);
    }

    pass_die("Error: %s is not in the password store.", pass_name);
    return 1;
}

int cmd_find(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "find");
}

int cmd_grep(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "grep");
}

int cmd_insert(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "insert");
}

int cmd_edit(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "edit");
}

int cmd_generate(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "generate");
}

int cmd_delete(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "delete");
}

int cmd_copy_move(PassConfig *cfg, int argc, char **argv, int move)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, move ? "mv" : "cp");
}

int cmd_git(PassConfig *cfg, int argc, char **argv)
{
    (void)argc;
    (void)argv;
    return cmd_not_implemented(cfg, "git");
}

static int dispatch_copy_move(PassConfig *cfg, int argc, char **argv)
{
    int move = pass_streq(argv[0], "mv") || pass_streq(argv[0], "rename");
    return cmd_copy_move(cfg, argc - 1, argv + 1, move);
}

int cmd_dispatch(PassConfig *cfg, int argc, char **argv)
{
    const char *command;

    if (cfg == NULL || argv == NULL || argc < 1) {
        return 1;
    }
    if (argc < 2) {
        return cmd_show(cfg, 0, NULL);
    }

    command = argv[1];
    if (command == NULL) {
        return cmd_show(cfg, 0, NULL);
    }

    if (pass_streq(command, "help") || pass_streq(command, "--help") ||
        pass_streq(command, "-h")) {
        return cmd_help(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "version") || pass_streq(command, "--version")) {
        return cmd_version(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "init")) {
        return cmd_init(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "show") || pass_streq(command, "ls") ||
        pass_streq(command, "list")) {
        return cmd_show(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "find") || pass_streq(command, "search")) {
        return cmd_find(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "grep")) {
        return cmd_grep(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "insert") || pass_streq(command, "add")) {
        return cmd_insert(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "edit")) {
        return cmd_edit(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "generate")) {
        return cmd_generate(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "delete") || pass_streq(command, "rm") ||
        pass_streq(command, "remove")) {
        return cmd_delete(cfg, argc - 2, argv + 2);
    }
    if (pass_streq(command, "rename") || pass_streq(command, "mv") ||
        pass_streq(command, "copy") || pass_streq(command, "cp")) {
        return dispatch_copy_move(cfg, argc - 1, argv + 1);
    }
    if (pass_streq(command, "git")) {
        return cmd_git(cfg, argc - 2, argv + 2);
    }

    /* Upstream pass treats an unknown first argument as a pass name. */
    return cmd_show(cfg, argc - 1, argv + 1);
}
