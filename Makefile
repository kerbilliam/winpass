# Daily-driver build: MSYS2 UCRT64 gcc
# From an UCRT64 shell, or from PowerShell if C:\msys64\ucrt64\bin is on PATH:
#   make
#   .\pass.exe version

CC      ?= gcc
CFLAGS  ?= -std=c11 -Wall -Wextra -Wpedantic -Wshadow -Wconversion -g -O0 -Iinclude
LDFLAGS ?=
LDLIBS  ?=

SRCS := src/main.c src/cmd.c src/config.c src/util.c src/path.c \
        src/proc.c src/store.c src/gpg.c src/gitops.c src/clip.c \
		src/tree.c
OBJS := $(SRCS:.c=.o)

.PHONY: all clean

all: pass.exe

pass.exe: $(OBJS)
	$(CC) $(CFLAGS) -o $@ $(OBJS) $(LDFLAGS) $(LDLIBS)

src/%.o: src/%.c
	$(CC) $(CFLAGS) -c -o $@ $<

clean:
	rm -f $(OBJS) pass.exe pass
