# Build the Windows installer from the folder made by scripts/package.sh.
param(
    [Parameter(Mandatory = $true)][string]$Package,
    [Parameter(Mandatory = $true)][string]$Output
)
$ErrorActionPreference = 'Stop'
$packageDir = (Resolve-Path -LiteralPath $Package).Path
$outputDir = (New-Item -ItemType Directory -Force $Output).FullName
$version = & python (Join-Path $PSScriptRoot '..\check_versions.py') --version
if ($LASTEXITCODE -ne 0 -or $version -notmatch '^\d+\.\d+\.\d+$') { throw 'No application version' }

$source = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
$sum = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'
$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$work = Join-Path $temp ("owo-inno-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $work | Out-Null
try {
    $download = Join-Path $work 'innosetup.exe'
    $inno = Join-Path $work 'compiler'
    Invoke-WebRequest -UseBasicParsing -Uri $source -OutFile $download
    if ((Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash -ne $sum) {
        throw 'Inno Setup SHA-256 does not match'
    }

    $options = "/CURRENTUSER /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /DIR=`"$inno`""
    $done = Start-Process -FilePath $download -ArgumentList $options -Wait -PassThru
    if ($done.ExitCode -ne 0) { throw "Inno Setup installation failed: $($done.ExitCode)" }
    & (Join-Path $inno 'ISCC.exe') "/DAppVersion=$version" "/DPackageDir=$packageDir" "/O$outputDir" (Join-Path $PSScriptRoot 'setup.iss')
    if ($LASTEXITCODE -ne 0) { throw "Compilation of the Windows installer failed: $LASTEXITCODE" }
    $setup = Join-Path $outputDir "owo-git-agent-v$version-windows-setup.exe"
    if (-not (Test-Path -LiteralPath $setup -PathType Leaf)) { throw "Installer missing: $setup" }
}
finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
