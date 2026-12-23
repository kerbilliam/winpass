# pass for Windows

A complete Windows port of [password-store](https://www.passwordstore.org/) (`pass`), rewritten in Rust.

The store format is unchanged: one GnuPG-encrypted file per secret, optional Git history, and the same `PASSWORD_STORE_*` environment variables. A store created on Linux can be used on Windows, and the reverse, as long as both sides share the GPG keys.

## What you need

- Rust (stable) with the MSVC toolchain
- GnuPG: `gpg.exe` ([Gpg4win](https://gpg4win.org/) or GnuPG)
- Git for Windows: `git.exe`, required for `pass git` and automatic commits
- Microsoft Edit: `edit.exe` (included on current Windows 11, or `winget install Microsoft.Edit`),
    required for password editing with `pass edit`.
    Can be changed using `EDITOR` or `VISUAL` environment variables.

`gpg.exe` and `git.exe` are resolved from `PATH` and from the usual install locations. Each command checks for the tool it actually needs: `pass ls` does not require GnuPG; `pass show Email/example` does.

## Build

```powershell
cargo build --release
```

The binary is located in `target\release\pass.exe`.

Place `pass.exe` in a directory within `PATH`.

## PowerShell tab completion

Add the following line to your PowerShell profile.
Replace `<winpass root>` with the directory you have
winpass cloned to.
The path to the profile file can be found with `$PROFILE`.

```powershell
. "<winpass root>\winpass\completion\pass.ps1"
```

Then Tab completes commands, flags, GPG key IDs, and pass names.
Completion lists store names only. It does not decrypt entries.

## First use

```powershell
pass init <GPG PUBLIC KEY ID>
pass insert Email/example.com
pass show Email/example.com
pass generate -c Email/other.com 20
pass git init
```

The default store is `%USERPROFILE%\.password-store`. Override it with `PASSWORD_STORE_DIR`.

Example:
```powershell
setx PASSWORD_STORE_DIR %USERPROFILE%\.local\share\password-store
```

## Commands

All upstream verbs are implemented:

| Command | Aliases | Purpose |
| --- | --- | --- |
| `init` | | Create or re-key the store |
| `ls` | `list`, `show` with a folder | Draw the tree |
| `show` | default when the argument is a pass name | Decrypt and print |
| `find` | `search` | Match entry names |
| `grep` | | Search decrypted contents |
| `insert` | `add` | Read a secret from the console or stdin |
| `edit` | | Decrypt, edit, re-encrypt |
| `generate` | | Create a random password |
| `rm` | `remove`, `delete` | Delete an entry or folder |
| `mv` | `rename` | Move and re-encrypt if needed |
| `cp` | `copy` | Copy and re-encrypt if needed |
| `git` | | Run `git.exe` inside the store |
| `otp` | | Generate, store, and validate TOTP/HOTP tokens |
| `help` / `version` | | Usage and version |

`show --clip` copies one line to the Windows clipboard and restores the previous contents
after `PASSWORD_STORE_CLIP_TIME` seconds (default 45).
Clipboard history and cloud clipboard are asked to ignore the secret.

`show --qrcode` draws a QR code in the terminal.

## OTP tokens

`pass otp` is a first-party command, not a Bash extension.
It stores tokens as `otpauth://` lines, the same public Key Uri Format used by authenticator apps.
Codes are computed from RFC 4226 (HOTP) and RFC 6238 (TOTP).

```powershell
pass otp insert totp-secret
pass otp append Email/example.com
pass otp totp-secret
pass otp uri -q totp-secret
pass otp validate "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example"
```

A token can live in its own entry or next to a password.
Lines may be prefixed with `otp:` or `otpauth:`.
HOTP counters are incremented and committed when the store is a Git repository.
Decrypted OTP files follow the same UTF-8 + LF rules as passwords.

## Encoding rules

Unix `pass` stores UTF-8 text with LF line endings. Windows tools often do not:

- Microsoft Edit saves a one-line file with CRLF on Windows, and the user can
    convert the buffer to UTF-16 or add a BOM.
- Notepad may save UTF-16 LE.
- Console pipes may deliver UTF-8, UTF-16, or a legacy code page.

Every read path (decrypt, insert, edit, grep) decodes those forms.
Every write path encrypts **UTF-8 with LF only**, no BOM.
That is what keeps a Windows edit from breaking a Linux checkout.

Pass names are UTF-8 with `/` separators, even though the filesystem uses `\`.

## Editing passwords

The default editor is Microsoft `edit.exe`. Set `EDITOR` (or `VISUAL`) to use another editor:

```powershell
$env:EDITOR = "notepad.exe"
$env:EDITOR = "code --wait"
```

`edit.exe` is a reasonable default: it is a local TUI, it does not write `.bak` files,
and it does not currently persist a recent-files list. It cannot, by itself, make editing fully safe:

- Any external editor needs a plaintext file.
- Windows has no `/dev/shm` RAM filesystem, so that file is on disk.
- Edit can change encoding and line endings.

This port therefore:

1. Writes the decrypted entry to a private directory under `%LOCALAPPDATA%\pass\tmp`.
2. Restricts that directory with a DACL that grants access only to the current user.
3. Marks the files temporary and not content-indexed.
4. After the editor exits, decodes whatever was saved and normalizes to UTF-8 + LF.
5. Re-encrypts, then overwrites and deletes the temp file.
6. Repeats that wipe on error, Ctrl+C, and process exit.

Prefer editors that wait until the window closes. `notepad.exe` on some Windows versions can return immediately.

## Security notes

- Passwords are never placed on a command line. GnuPG reads plaintext from stdin.
- Child processes are started with an argument array, not through `cmd.exe`
    (except `.cmd` / `.bat` editors, which Windows cannot launch directly).
- Pass names containing `..`, a drive prefix, or an absolute path are rejected.
- Secret buffers are wiped when they go out of scope.
- Temporary plaintext files are ACL-restricted and deleted; they are not left in `%TEMP%`.
- `PASSWORD_STORE_SIGNING_KEY` still requires detached signatures on `.gpg-id`.

Windows cannot match `/dev/shm`. Disk encryption (BitLocker) and a locked screen remain important.

## Environment variables

Same names as upstream `pass`, plus:

| Variable | Meaning |
| --- | --- |
| `PASSWORD_STORE_DIR` | Store location |
| `PASSWORD_STORE_KEY` | Override `.gpg-id` |
| `PASSWORD_STORE_GPG_OPTS` | Extra `gpg.exe` flags |
| `PASSWORD_STORE_CLIP_TIME` | Seconds before clipboard restore |
| `PASSWORD_STORE_GENERATED_LENGTH` | Default generated length |
| `PASSWORD_STORE_CHARACTER_SET` | `tr`-style set, default `[:punct:][:alnum:]` |
| `PASSWORD_STORE_CHARACTER_SET_NO_SYMBOLS` | Set used by `generate -n` |
| `PASSWORD_STORE_SIGNING_KEY` | Required signing fingerprints |
| `PASSWORD_STORE_ENABLE_EXTENSIONS` | Set to `true` to allow store extensions |
| `EDITOR` / `VISUAL` | Editor for `pass edit` (default `edit.exe`) |
| `PASSWORD_STORE_GPG` | Explicit `gpg.exe` path |
| `PASSWORD_STORE_GIT` | Explicit `git.exe` path |

## How the code is organized

Read `src/main.rs` first. It loads config, then dispatches.

```
src/main.rs          startup, console UTF-8, Ctrl+C wipe
src/config.rs        PASSWORD_STORE_* and defaults
src/cli.rs           option parsing (`-c2`, `-fe`, ...)
src/otp.rs           HOTP/TOTP, Base32, and otpauth:// parsing
src/commands/        one module per verb, including otp
src/encoding.rs      UTF-8 / UTF-16 / CRLF normalization
src/secret.rs        buffers that wipe themselves on drop
src/gpg.rs           gpg.exe encrypt, decrypt, key listing
src/git.rs           git.exe commits and passthrough
src/recipients.rs    .gpg-id lookup and re-encryption
src/editor.rs        edit.exe / EDITOR and post-edit normalization
src/temp.rs          private temp directories and wipe-on-exit
src/clipboard.rs     Win32 clipboard and timed restore
src/generate.rs      CSPRNG passwords and POSIX character classes
src/paths.rs         pass names, sneaky-path checks
src/process.rs       find and run gpg.exe / git.exe
completion/pass.ps1  PowerShell tab completion
```

### Rust ideas used throughout

- **`Result` and `?`**: fallible functions return `Result<T>`. `?` returns early on error instead of checking integer codes.
- **Ownership**: a value has one owner. When the owner goes out of scope, `Drop` runs. `SecretString` uses that to wipe password memory.
- **Modules**: `mod encoding;` loads `encoding.rs`. `pub` items are visible to other modules.
- **No shell**: `std::process::Command` takes separate arguments, so a pass name cannot become a second command.

## Tests

```powershell
cargo test
```

Unit tests cover encoding, path checks, and character sets.
Integration tests create a throwaway GnuPG key and store; they need `gpg.exe`.

## Compatibility

1. One secret per `*.gpg` file; the first line is the password.
2. Recipients live in `.gpg-id`, one key id per line.
3. Pass names use `/`.
4. Plaintext inside `.gpg` files is UTF-8 with LF endings.
5. Sync with Git. Do not invent a second store format.

Bash extensions from Unix `pass` can run if Git Bash is
installed and `PASSWORD_STORE_ENABLE_EXTENSIONS=true`.
Windows-native extensions may be `.exe`, `.cmd`, or `.ps1`.

## AI Disclaimer
This Windows Rust port is completely AI generated using
Grok 4.7 in Grok Build (formerly known as Cursor).
It was created merely out of necessity and not for the craft.

## License

GPLv2 or later, matching upstream password-store. See `COPYING`.
