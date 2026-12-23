# PowerShell tab completion for pass, the Windows port of password-store.
#
# Load this file from your PowerShell profile:
#
#     . C:\Users\WKnig\Projects\winpass\completion\pass.ps1
#
# After that, Tab completes commands, flags, GPG key IDs, and pass names.
# Completion only lists store *names*. It never decrypts an entry and never
# prints a password.
#
# The store location matches the program:
#   1. $env:PASSWORD_STORE_DIR, if set
#   2. $env:USERPROFILE\.password-store
#
# Do not call Set-StrictMode here. This file is dotted into $PROFILE, so a
# session-wide strict mode would leak into the user's prompt and other scripts.

$script:PassCommands = @(
    'init', 'ls', 'list', 'show', 'find', 'search', 'grep',
    'insert', 'add', 'edit', 'generate', 'rm', 'remove', 'delete',
    'mv', 'rename', 'cp', 'copy', 'git', 'otp', 'help', 'version'
)

$script:PassGitCommands = @(
    'init', 'status', 'add', 'commit', 'push', 'pull', 'log',
    'config', 'remote', 'diff', 'show', 'reflog', 'rebase'
)

$script:PassOtpCommands = @(
    'code', 'show', 'insert', 'add', 'append', 'uri', 'validate', 'help'
)

function Get-PassStoreDir {
    if ($env:PASSWORD_STORE_DIR) {
        return $env:PASSWORD_STORE_DIR
    }
    if ($env:USERPROFILE) {
        return (Join-Path $env:USERPROFILE '.password-store')
    }
    return $null
}

function ConvertTo-PassCompletionResult {
    param(
        [Parameter(Mandatory = $true)]
        [string] $Text,
        [string] $ToolTip = $Text,
        [System.Management.Automation.CompletionResultType] $ResultType =
            [System.Management.Automation.CompletionResultType]::ParameterValue
    )

    # Native completers should return the value the user will see. Quote names
    # that contain spaces so PowerShell keeps them as one argument.
    $completion = $Text
    if ($Text -match "[\s']") {
        $completion = "'" + ($Text -replace "'", "''") + "'"
    }

    return [System.Management.Automation.CompletionResult]::new(
        $completion,
        $Text,
        $ResultType,
        $ToolTip
    )
}

function Get-PassMatchingResults {
    param(
        [string[]] $Candidates,
        [string] $WordToComplete,
        [string] $ToolTipPrefix = ''
    )

    $word = if ($null -eq $WordToComplete) { '' } else { $WordToComplete }
    foreach ($candidate in $Candidates) {
        if ($candidate -like "$word*") {
            $tip = if ($ToolTipPrefix) { "$ToolTipPrefix $candidate" } else { $candidate }
            ConvertTo-PassCompletionResult -Text $candidate -ToolTip $tip
        }
    }
}

function Get-PassStoreEntries {
    param(
        [string] $WordToComplete,
        [switch] $FoldersOnly
    )

    $store = Get-PassStoreDir
    if (-not $store -or -not (Test-Path -LiteralPath $store -PathType Container)) {
        return @()
    }

    # Accept both slash styles while the user is typing.
    $prefix = if ($WordToComplete) { $WordToComplete -replace '\\', '/' } else { '' }
    $results = New-Object System.Collections.Generic.List[object]

    $items = Get-ChildItem -LiteralPath $store -Recurse -Force -ErrorAction SilentlyContinue
    foreach ($item in $items) {
        $relative = $item.FullName.Substring($store.TrimEnd('\', '/').Length).TrimStart('\', '/')
        if (-not $relative) {
            continue
        }

        $parts = $relative -split '[\\/]'
        # Hide .git, .extensions, .gpg-id, and other dot-files, matching `pass ls`.
        if ($parts | Where-Object { $_ -like '.*' }) {
            continue
        }

        if ($item.PSIsContainer) {
            $name = ($parts -join '/') + '/'
            # `-like 'Email/*'` also matches `Email/` itself, because `*` can be
            # empty. Skip the folder the user has already typed in full.
            if ($name -like "$prefix*" -and $name -ne $prefix) {
                $results.Add((ConvertTo-PassCompletionResult -Text $name -ToolTip "folder $name" -ResultType ProviderContainer))
            }
            continue
        }

        if ($FoldersOnly) {
            continue
        }
        if ($item.Extension -ne '.gpg') {
            continue
        }

        $name = ($parts -join '/')
        if ($name.EndsWith('.gpg')) {
            $name = $name.Substring(0, $name.Length - 4)
        }
        if ($name -like "$prefix*" -and $name -ne $prefix) {
            $results.Add((ConvertTo-PassCompletionResult -Text $name -ToolTip "entry $name"))
        }
    }

    return $results
}

function Get-PassGpgKeys {
    param([string] $WordToComplete)

    $gpg = Get-Command gpg.exe -ErrorAction SilentlyContinue
    if (-not $gpg) {
        $gpg = Get-Command gpg -ErrorAction SilentlyContinue
    }
    if (-not $gpg) {
        return @()
    }

    # --list-secret-keys matches Unix pass completion: init usually names the
    # key that will decrypt the store. --batch avoids a pinentry prompt.
    $lines = & $gpg.Source --batch --list-secret-keys --with-colons 2>$null
    $keys = New-Object System.Collections.Generic.List[string]
    foreach ($line in $lines) {
        $fields = $line -split ':'
        if ($fields.Count -lt 10) {
            continue
        }
        if ($fields[0] -eq 'fpr' -and $fields[9]) {
            $keys.Add($fields[9])
        }
        if ($fields[0] -eq 'uid' -and $fields[9]) {
            $keys.Add($fields[9])
        }
    }

    return Get-PassMatchingResults -Candidates ($keys | Select-Object -Unique) -WordToComplete $WordToComplete -ToolTipPrefix 'gpg'
}

function Get-PassCommandElements {
    param($CommandAst)

    $elements = @()
    foreach ($element in $CommandAst.CommandElements) {
        $elements += $element.Extent.Text.Trim("'`"")
    }
    return $elements
}

function Get-PassCompletion {
    param(
        [string] $WordToComplete,
        $CommandAst,
        [int] $CursorPosition
    )

    $null = $CursorPosition
    $tokens = @(Get-PassCommandElements -CommandAst $CommandAst)
    if ($tokens.Count -eq 0) {
        return
    }

    # tokens[0] is pass / pass.exe. Arguments already finished are kept in
    # $finished. The word under the cursor is $WordToComplete and is not
    # treated as a finished argument.
    $args = @()
    if ($tokens.Count -gt 1) {
        $args = @($tokens[1..($tokens.Count - 1)])
    }
    $finished = @($args)
    if ($finished.Count -gt 0 -and $WordToComplete -and $finished[-1] -eq $WordToComplete) {
        if ($finished.Count -eq 1) {
            $finished = @()
        }
        else {
            $finished = @($finished[0..($finished.Count - 2)])
        }
    }

    $command = if ($finished.Count -ge 1) { $finished[0] } else { $null }
    $previous = if ($finished.Count -ge 1) { $finished[-1] } else { $null }

    # First argument: commands, plus pass names because `pass Email/foo` is show.
    if (-not $command) {
        Get-PassMatchingResults -Candidates $script:PassCommands -WordToComplete $WordToComplete -ToolTipPrefix 'command'
        Get-PassStoreEntries -WordToComplete $WordToComplete
        return
    }

    switch -Regex ($command) {
        '^(help|version|--help|--version|-h)$' { return }

        '^init$' {
            if ($previous -in @('-p', '--path')) {
                Get-PassStoreEntries -WordToComplete $WordToComplete -FoldersOnly
                return
            }
            Get-PassMatchingResults -Candidates @('-p', '--path') -WordToComplete $WordToComplete
            Get-PassGpgKeys -WordToComplete $WordToComplete
            return
        }

        '^(ls|list|edit)$' {
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^show$' {
            Get-PassMatchingResults -Candidates @('-c', '--clip', '-q', '--qrcode') -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^(find|search)$' {
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^grep$' {
            Get-PassMatchingResults -Candidates @('-i', '-v', '-n', '-F', '-E', '-w', '-x') -WordToComplete $WordToComplete
            return
        }

        '^(insert|add)$' {
            Get-PassMatchingResults -Candidates @('-e', '--echo', '-m', '--multiline', '-f', '--force') -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^generate$' {
            Get-PassMatchingResults -Candidates @(
                '-n', '--no-symbols', '-c', '--clip', '-q', '--qrcode',
                '-i', '--in-place', '-f', '--force'
            ) -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^(rm|remove|delete)$' {
            Get-PassMatchingResults -Candidates @('-r', '--recursive', '-f', '--force') -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^(mv|rename|cp|copy)$' {
            Get-PassMatchingResults -Candidates @('-f', '--force') -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
            return
        }

        '^git$' {
            Get-PassMatchingResults -Candidates $script:PassGitCommands -WordToComplete $WordToComplete -ToolTipPrefix 'git'
            return
        }

        '^otp$' {
            $otpCommand = if ($finished.Count -ge 2) { $finished[1] } else { $null }
            if (-not $otpCommand) {
                Get-PassMatchingResults -Candidates $script:PassOtpCommands -WordToComplete $WordToComplete -ToolTipPrefix 'otp'
                Get-PassMatchingResults -Candidates @('-c', '--clip', '-q', '--quiet') -WordToComplete $WordToComplete
                Get-PassStoreEntries -WordToComplete $WordToComplete
                return
            }

            switch ($otpCommand) {
                { $_ -in @('insert', 'add') } {
                    if ($previous -in @('-i', '--issuer', '-a', '--account', '-p', '--path')) {
                        if ($previous -in @('-p', '--path')) {
                            Get-PassStoreEntries -WordToComplete $WordToComplete -FoldersOnly
                        }
                        return
                    }
                    Get-PassMatchingResults -Candidates @(
                        '-f', '--force', '-e', '--echo', '-s', '--secret',
                        '-i', '--issuer', '-a', '--account', '-p', '--path'
                    ) -WordToComplete $WordToComplete
                    Get-PassStoreEntries -WordToComplete $WordToComplete
                }
                'append' {
                    if ($previous -in @('-i', '--issuer', '-a', '--account')) {
                        return
                    }
                    Get-PassMatchingResults -Candidates @(
                        '-f', '--force', '-e', '--echo', '-s', '--secret',
                        '-i', '--issuer', '-a', '--account'
                    ) -WordToComplete $WordToComplete
                    Get-PassStoreEntries -WordToComplete $WordToComplete
                }
                'uri' {
                    Get-PassMatchingResults -Candidates @('-c', '--clip', '-q', '--qrcode') -WordToComplete $WordToComplete
                    Get-PassStoreEntries -WordToComplete $WordToComplete
                }
                'validate' { return }
                default {
                    Get-PassMatchingResults -Candidates @('-c', '--clip', '-q', '--quiet') -WordToComplete $WordToComplete
                    Get-PassStoreEntries -WordToComplete $WordToComplete
                }
            }
            return
        }

        default {
            # Unknown first argument is treated as a pass name, same as the program.
            Get-PassMatchingResults -Candidates @('-c', '--clip', '-q', '--qrcode') -WordToComplete $WordToComplete
            Get-PassStoreEntries -WordToComplete $WordToComplete
        }
    }
}

Register-ArgumentCompleter -Native -CommandName @('pass', 'pass.exe') -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    Get-PassCompletion -WordToComplete $wordToComplete -CommandAst $commandAst -CursorPosition $cursorPosition
}
