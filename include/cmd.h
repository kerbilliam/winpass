#ifndef WINPASS_CMD_H
#define WINPASS_CMD_H

#include "pass.h"

typedef int (*PassCmdFn)(PassConfig *cfg, int argc, char **argv);

int cmd_help(PassConfig *cfg, int argc, char **argv);
int cmd_version(PassConfig *cfg, int argc, char **argv);
int cmd_init(PassConfig *cfg, int argc, char **argv);
int cmd_show(PassConfig *cfg, int argc, char **argv);
int cmd_find(PassConfig *cfg, int argc, char **argv);
int cmd_grep(PassConfig *cfg, int argc, char **argv);
int cmd_insert(PassConfig *cfg, int argc, char **argv);
int cmd_edit(PassConfig *cfg, int argc, char **argv);
int cmd_generate(PassConfig *cfg, int argc, char **argv);
int cmd_delete(PassConfig *cfg, int argc, char **argv);
int cmd_copy_move(PassConfig *cfg, int argc, char **argv, int move);
int cmd_git(PassConfig *cfg, int argc, char **argv);

int cmd_dispatch(PassConfig *cfg, int argc, char **argv);

#endif
