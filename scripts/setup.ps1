# Builds OwO! Git Agent and installs it for the current user, on Windows.
# Run it again to update: a program that runs is started again as the new version.
# If something is unfinished there, it says what. -Force breaks that off.
#   powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\setup.ps1 -Remove
param([switch]$Remove, [switch]$NoWindow, [switch]$Force)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)

if ($Remove) {
    # Windows does not delete a running program, so a copy does it.
    $program = Join-Path $env:LOCALAPPDATA 'Programs\OwO! Git Agent\owo-git-agent.exe'
    if (-not (Test-Path $program)) { Write-Output "Not installed: $program"; exit 0 }
    $helper = Join-Path $env:TEMP 'owo-git-agent-uninstall.exe'
    Copy-Item $program $helper -Force
    & $helper uninstall
    $code = $LASTEXITCODE
    Remove-Item $helper -Force
    exit $code
}

function Test-Tool($name, $lowest, $source) {
    $found = $null
    if (Get-Command $name -ErrorAction SilentlyContinue) {
        $text = (& $name --version | Out-String)
        if ($text -match '\d+(\.\d+)+') { $found = [version]$Matches[0] }
    }
    if ($found -and $found -ge [version]$lowest) { return $true }
    Write-Warning "Needed: $name $lowest or newer, found: $found. See $source"
    return $false
}

function Invoke-Step($text, $command) {
    Write-Output $text
    & $command
    if ($LASTEXITCODE -ne 0) { throw "Failed: $text" }
}

$ready = @(
    (Test-Tool 'git' '2.45' 'https://git-scm.com/downloads'),
    (Test-Tool 'node' '22.0' 'https://nodejs.org'),
    (Test-Tool 'cargo' '1.0' 'https://rustup.rs (with the Visual Studio C++ Build Tools)')
)
if ($ready -contains $false) { exit 1 }

Invoke-Step '1/4 Building the interface' {
    npm --prefix web ci --no-fund --no-audit --loglevel=error
    if ($LASTEXITCODE -eq 0) { npm --prefix web run --silent build | Out-Null }
}
Invoke-Step '2/4 Building the program (some minutes the first time)' { cargo build --release --locked --quiet }
$options = @()
if ($Force) { $options += '--force' }
if (-not $NoWindow) {
    Write-Output '3/4 Building the desktop window (a download of about 150 MB the first time)'
    npm --prefix desktop ci --no-fund --no-audit --loglevel=error
    if ($LASTEXITCODE -eq 0) { npm --prefix desktop run --silent pack | Out-Null }
    # Everything works without it, only in a window of the browser.
    if ($LASTEXITCODE -eq 0) { $options += @('--shell', 'desktop\out\shell') }
    else { Write-Warning 'The desktop window could not be built. The browser is used instead.' }
}
Invoke-Step '4/4 Installing' { & .\target\release\owo-git-agent.exe install @options }
