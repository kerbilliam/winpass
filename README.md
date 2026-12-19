# winpass

A Windows C port of [password-store](https://www.passwordstore.org/) (`pass`).

The goal is a command-line client that can read and write the same password
store as Linux `pass`: a directory of GnuPG-encrypted files, optional Git
history, and the same `gpg` / `git` command-line tools.

This tree is starter code. `pass version` and `pass help` work. The other
commands are stubs with a planned implementation order below.

## Compiler

Use **MSYS2 UCRT64 `gcc`** as the daily compiler.

You already have it at `C:\msys64\ucrt64\bin\gcc.exe`. That toolchain produces
native Windows binaries linked against the Universal C Runtime. It is a good
fit for learning C, the warnings are strict, and a Makefile stays simple.

Use **MSVC `cl`** from Visual Studio 2022 as a second compiler, not the first
one. `cl` is useful later for the Visual Studio debugger and for checking that
the code still builds with Microsoft's headers. It is less convenient as a
day-to-day C learning compiler: you need a Developer Command Prompt, and the
warning flags and CRT helpers differ from gcc.

Avoid the MSYS POSIX compiler (`C:\msys64\usr\bin\gcc.exe`) if you have it.
That one targets the MSYS runtime, not a normal Windows `pass.exe`.

Runtime dependencies, already on this machine:

- GnuPG: `C:\Program Files\GnuPG\bin\gpg.exe`
- Git: `C:\Program Files\Git\cmd\git.exe`

## Build

UCRT64 gcc, from PowerShell:

```powershell
gcc -std=c11 -Wall -Wextra -Wpedantic -g -Iinclude -o pass.exe src\main.c src\cmd.c src\config.c src\util.c src\path.c src\proc.c src\store.c src\gpg.c src\gitops.c src\clip.c
.\pass.exe version
.\pass.exe help
```

Or:

```powershell
.\build-gcc.bat
```

If GNU `make` is available:

```powershell
make
```

MSVC, from **x64 Native Tools Command Prompt for VS 2022**:

```bat
build.bat
pass.exe version
```

## File and function layout

Keep one job per file. Commands parse arguments and print results. Helpers do
the filesystem, process, GPG, Git, and clipboard work.

```
include/          public headers, one per module
src/main.c        load config, then dispatch
src/cmd.c         command table and CLI parsing
src/config.c      PASSWORD_STORE_* environment and defaults
src/util.c        die/warn, wipe, yes/no, string helpers
src/path.c        store paths, sneaky-path checks, mkdir
src/store.c       list/find, .gpg-id lookup
src/proc.c        CreateProcess wrapper used by gpg and git
src/gpg.c         encrypt, decrypt, recipient loading
src/gitops.c      repo detection, add/commit, git passthrough
src/clip.c        Windows clipboard copy and timed restore
```

Call direction:

```
main -> cmd_* -> store / gpg / gitops / clip
                      |        |
                      +--> proc_run
                      +--> path / util / config
```

`cmd.c` should stay thin. When a command grows, move its parser into that
command's own file, for example `src/cmd_insert.c`, and leave dispatch in
`cmd.c`.

Do not invoke `gpg` or `git` with `system()` or `cmd.exe`. Build an `argv`
array and call `proc_run()`.

## Implementation plan

Work in this order. Each piece should compile and be testable before the next
one starts.

### Piece 0 — starter (done)

- Config load, help, version, command dispatch
- Path helpers and sneaky-path rejection
- Stub modules with the intended function signatures

Check: `pass version`, `pass help`, `pass show Email/example.com` reports that
`show` is not implemented.

### Piece 1 — `proc_run`

Implement `proc_quote_arg()` and `proc_run()` in `src/proc.c`.

- Quote arguments with the Windows `CreateProcess` rules
- Support inherit-stdio, stdin feed, and stdout capture
- Search `PATH` for `gpg.exe` and `git.exe`

Check: a temporary debug command, or a small `proc_run` test, can run
`gpg --version` and `git --version` and capture the output.

### Piece 2 — store listing (`ls` / `show` with no file)

Implement `store_list()` and wire it into `cmd_show()` when the target is a
directory or missing.

- Default store: `%USERPROFILE%\.password-store`
- Honor `PASSWORD_STORE_DIR`
- Print entry names without the `.gpg` suffix
- Skip `.git` and `.extensions`

Check: `pass ls` matches the names in an existing store copied from Linux.

### Piece 3 — decrypt (`show`)

Implement `gpg_decrypt_file()` and the file branch of `cmd_show()`.

- Map `Email/example.com` to `Email\example.com.gpg`
- Decrypt with `gpg --decrypt`
- Print plaintext to stdout

Check: an entry created by Linux `pass` decrypts on Windows with the same key.

### Piece 4 — encrypt (`insert`)

Implement recipient loading from `.gpg-id`, hidden console input, and
`gpg_encrypt_to_file()`.

- Confirm overwrite unless `--force`
- Support `--echo` and `--multiline`
- Pipe plaintext to `gpg` on stdin

Check: `pass insert Test/win` then Linux `pass show Test/win` returns the same
secret.

### Piece 5 — `init` and recipients

- Write `.gpg-id`
- Walk parent folders for the nearest `.gpg-id`
- Honor `PASSWORD_STORE_KEY`
- Re-encrypt existing files when recipients change

Check: a store with a subfolder `.gpg-id` encrypts new files to the subfolder
key.

### Piece 6 — `generate`, `rm`, `mv`, `cp`

- `BCryptGenRandom` instead of `/dev/urandom`
- Expand `[:alnum:]` and `[:punct:]` character classes
- `--in-place` replaces only the first line
- `mv` / `cp` re-encrypt when the destination uses different recipients

### Piece 7 — Git sync

Implement `src/gitops.c` and `cmd_git()`.

- `pass git init` creates the repo, commits current files, writes `.gitattributes`
- Mutating commands commit when the store is a Git repo
- `pass git pull` / `pass git push` are the Windows/Linux sync path

Check: create an entry on Windows, push, pull on Linux, and decrypt it there.

### Piece 8 — clipboard, edit, find, grep

- Win32 clipboard with restore after `PASSWORD_STORE_CLIP_TIME`
- `edit` decrypts to a temp file, launches `EDITOR`, re-encrypts, wipes the temp
- `find` searches names; `grep` decrypts and searches contents

### Piece 9 — compatibility polish

- `PASSWORD_STORE_SIGNING_KEY` and `.gpg-id.sig`
- Nested Git repos
- UTF-8 pass names via `wmain`
- Restrict store directory ACLs to the current user
- QR output if you want `--qrcode`

Bash extensions are out of scope for a native C port unless you also depend on
Bash.

## Compatibility rules

These are the rules that keep a Windows store usable on Linux:

1. One secret per `*.gpg` file, first line is the password.
2. Recipients live in `.gpg-id`, one key id per line.
3. Pass names use `/` even though Windows paths use `\`.
4. Prefer Unix newlines inside decrypted password files.
5. Sync with Git; do not invent a second store format.

## Security rules

1. Never put a password on a command line.
2. Never build a shell command string.
3. Reject `..` in pass names.
4. Wipe plaintext buffers with `pass_wipe()`.
5. Keep temporary edit files out of the store and delete them afterward.
