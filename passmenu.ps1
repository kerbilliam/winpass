# passmenu

$MENU_PROG = "wlines.exe"
$PASS_PROG = "pass.exe"

function Test-Program {
	[CmdletBinding()]
	param(
		[Parameter(Mandatory)][string]$Program
	)
	return [bool](Get-Command $Program -CommandType Application -ErrorAction SilentlyContinue)
}

foreach ($p in $MENU_PROG, $PASS_PROG) {
	if (-not (Test-Program $p)) {
		Write-Error "$p not installed in PATH."
		exit 1
	}
}


$store = $env:PASSWORD_STORE_DIR

if (-not $store) {
	$store = "$env:USERPROFILE\.password-store"
}

# list store entries
$store = (Get-Item -LiteralPath $store).FullName.TrimEnd('\')
$prefix = '^' + [regex]::Escape($store + '\')

$entry = Get-ChildItem -LiteralPath $store -Recurse -File -Filter *.gpg |
ForEach-Object {
	$_.FullName -replace $prefix -replace '\.gpg$'
} | & $MENU_PROG


if (-not $entry) {
	exit 0
}

& $PASS_PROG show --clip $entry *> $null

