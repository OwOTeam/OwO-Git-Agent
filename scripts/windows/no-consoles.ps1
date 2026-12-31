# Installs a package, starts it as a person does, removes it, and looks for
# windows of a console: nobody should see one. Without Git, a message has to say
# so. It changes what is installed for this user, so it is for CI. Windows PowerShell, because only that can build the stand-in.
#   powershell -ExecutionPolicy Bypass -File scripts\windows\no-consoles.ps1 -Package out\owo-git-agent -Setup out\owo-git-agent-v1.0.1-windows-setup.exe
# -OnlyShow never fails, to see what an older package does.
param([Parameter(Mandatory = $true)][string]$Package, [string]$Setup, [switch]$OnlyShow)
$ErrorActionPreference = 'Stop'
Add-Type -IgnoreWarnings -Path (Join-Path $PSScriptRoot 'watch.cs')

$Package = (Resolve-Path $Package).Path
$program = Join-Path $Package 'owo-git-agent.exe'
$port = 7431
$service = "http://127.0.0.1:$port/api/v1"
$world = Join-Path ([IO.Path]::GetTempPath()) "owo-consoles-$PID"
$env:OWO_GIT_AGENT_HOME = Join-Path $world 'home'
$env:OWO_GIT_AGENT_PORT = "$port"
$env:OWO_TEST_CALLED = Join-Path $world 'called.txt'
$wrong = New-Object System.Collections.ArrayList
$installed = Join-Path $env:LOCALAPPDATA 'Programs\OwO! Git Agent'
$registration = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\owo-git-agent'
$version = $older = $null
if ($Setup) {
    if ((Test-Path -LiteralPath $installed) -or (Test-Path -LiteralPath $registration)) {
        throw 'The installer test requires a clean machine'
    }
    $Setup = (Resolve-Path -LiteralPath $Setup).Path
    if ((Split-Path -Leaf $Setup) -notmatch '^owo-git-agent-v(\d+\.\d+\.\d+)-windows-setup\.exe$') {
        throw "Unexpected installer name: $Setup"
    }
    $version = $Matches[1]
    $setupTemp = Join-Path $world ("Setup ! '" + [char]0x4e2d)
}

function Wait-Until($what, $seconds, $test) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) {
        if (& $test) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "Waited $seconds seconds for $what"
}

function Test-Service($version) {
    try {
        $health = Invoke-RestMethod -UseBasicParsing "$service/health" -TimeoutSec 3
        $health.app -eq 'owo-git-agent' -and (-not $version -or $health.version -eq $version)
    }
    catch { $false }
}

# As the page does it.
function Invoke-Service($method, $path, $body) {
    $token = [IO.File]::ReadAllText((Join-Path $env:OWO_GIT_AGENT_HOME 'token'))
    $more = @{}
    if ($null -ne $body) { $more = @{ Body = (ConvertTo-Json $body -Depth 30); ContentType = 'application/json' } }
    Invoke-RestMethod -UseBasicParsing -Method $method "$service$path" -Headers @{ Authorization = "Bearer $token" } -TimeoutSec 90 @more
}

function Get-ServiceProcess {
    Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess
}

function Invoke-Setup($mode) {
    $log = Join-Path $world 'setup.log'
    $temp = $env:TEMP
    $tmp = $env:TMP
    $env:TEMP = $setupTemp
    $env:TMP = $setupTemp
    try {
        $done = Start-Process -FilePath $Setup -ArgumentList "$mode /NORESTART /LOG=`"$log`"" -PassThru
    }
    finally {
        $env:TEMP = $temp
        $env:TMP = $tmp
    }
    [void]$done.Handle
    if (-not $done.WaitForExit(300000)) { throw 'The installer did not finish' }
    if ($done.ExitCode -ne 0) {
        Get-Content -LiteralPath $log -Tail 30 -ErrorAction SilentlyContinue | Out-Host
        throw "The installer failed: $($done.ExitCode)"
    }
    Wait-Until 'installer temporary files to be gone' 15 {
        @(Get-ChildItem -LiteralPath $setupTemp -Filter 'is-*.tmp' -Force).Count -eq 0
    }
}

function Get-RegisteredUninstaller($folder) {
    $entry = Get-ItemProperty -LiteralPath $registration
    if ($entry.DisplayName -ne 'OwO! Git Agent (Community)' -or $entry.DisplayVersion -ne $version) {
        throw "Unexpected Installed apps entry: $($entry.DisplayName) $($entry.DisplayVersion)"
    }
    $expected = '"' + (Join-Path $folder 'owo-git-agent-start.exe') + '" uninstall'
    if ($entry.UninstallString -ne $expected) { throw "Unexpected uninstall command: $($entry.UninstallString)" }
    $entry.UninstallString
}

function Set-OlderVersion($oldProgram, $currentVersion) {
    # Like app/tests/shop: replace the embedded marker in an installed test copy.
    $older = $currentVersion -replace '\d', '0'
    if ($older -eq $currentVersion) { throw 'Cannot make an older test version' }
    @'
from pathlib import Path
import sys

file = Path(sys.argv[1])
before, after = (f"owo-git-agent-version:{version}".encode() for version in sys.argv[2:])
data = file.read_bytes()
if len(before) != len(after) or before not in data:
    raise SystemExit("The version marker was not found")
file.write_bytes(data.replace(before, after))
'@ | python - $oldProgram $currentVersion $older
    if ($LASTEXITCODE -ne 0) { throw 'No older test program' }
    $older
}

# Prints everything, also when nothing is wrong. Returns the number of consoles.
function Show-Windows($when) {
    $seen = [Watch]::Seen()
    $consoles = @($seen | Where-Object { $_.IsConsole })
    Write-Host "`n== $when`: $($seen.Count) windows, $($consoles.Count) of a console"
    foreach ($one in $seen) {
        $mark = if ($one.IsConsole) { '!!' } else { '  ' }
        $lasted = if ($one.Lasted -lt 0) { 'stays' } else { "$($one.Lasted) ms" }
        Write-Host "$mark $($one.Time.ToString('HH:mm:ss.fff')) [$($one.Kind)] '$($one.Title)' $($one.State) $lasted"
        Write-Host "     $($one.Chain)"
    }
    # Windows Terminal is started by the system, so its chain does not say for whom.
    if ($consoles.Count -gt 0) {
        Write-Host 'Programs that started meanwhile:'
        foreach ($one in [Watch]::Programs()) {
            Write-Host "     $($one.Time.ToString('HH:mm:ss.fff')) $($one.Parent) -> $($one.Id) $($one.Name) $($one.Line)"
        }
    }
    $consoles.Count
}

function Watch-Step($when, $step) {
    [Watch]::Start()
    try { & $step }
    finally {
        [Watch]::Stop()
        $count = Show-Windows $when
        if ($count -gt 0) { [void]$wrong.Add("$when`: $count windows of a console") }
    }
}

function Wait-Window {
    Wait-Until 'the window' 60 { @([Watch]::Seen() | Where-Object { $_.Program -eq 'owo-git-agent-window.exe' }).Count -gt 0 }
}

New-Item -ItemType Directory -Force (Join-Path $world 'bin') | Out-Null
$claude = Join-Path $world 'bin\claude.exe'
Add-Type -OutputType ConsoleApplication -OutputAssembly $claude -TypeDefinition @'
public class StandIn {
    public static void Main(string[] words) {
        System.IO.File.AppendAllText(System.Environment.GetEnvironmentVariable("OWO_TEST_CALLED"), string.Join(" ", words) + "\r\n");
        System.Threading.Thread.Sleep(1500);
    }
}
'@
$env:PATH = (Join-Path $world 'bin') + ';' + $env:PATH

# Without this, seeing nothing would mean nothing.
[Watch]::Start()
Start-Process $claude -Wait
Start-Sleep -Milliseconds 500
[Watch]::Stop()
if ((Show-Windows 'One that is opened on purpose') -lt 1) { throw 'This computer does not show windows of a console, so nothing can be checked here.' }
Remove-Item $env:OWO_TEST_CALLED

foreach ($name in 'one', 'two') {
    $repository = Join-Path $world $name
    git init --quiet $repository
    git -C $repository -c user.name=Test -c user.email=test@example.com commit --quiet --allow-empty -m first
    if ($LASTEXITCODE -ne 0) { throw 'No repository' }
}

try {
    if ($Setup) {
        New-Item -ItemType Directory $setupTemp | Out-Null
        Watch-Step 'Fresh installation (double-click)' {
            Invoke-Setup ''
            Wait-Until 'the installed service' 60 { Test-Service $version }
            Wait-Window
        }
        [void](Get-RegisteredUninstaller $installed)
        if (Get-ChildItem -LiteralPath $installed -Filter 'unins*.exe') { throw 'Inno installed an uninstaller' }
        $window = Join-Path $installed 'window\owo-git-agent-window.exe'
        $data = Join-Path $env:OWO_GIT_AGENT_HOME 'desktop'
        Start-Process $window -ArgumentList "`"--data=$data`" --leave" -Wait
        Wait-Until 'the desktop window to stop' 30 { -not (Get-Process 'owo-git-agent-window' -ErrorAction SilentlyContinue) }
        [void](Invoke-Service 'Post' '/quit' @{})
        Wait-Until 'the service process to stop' 30 { -not (Get-Process 'owo-git-agent' -ErrorAction SilentlyContinue) }

        # Mimic an older, pre-registration install before starting it below.
        $older = Set-OlderVersion (Join-Path $installed 'owo-git-agent.exe') $version
        Remove-Item -LiteralPath $registration
    }
    else {
        & $program install --shell (Join-Path $Package 'window')
        if ($LASTEXITCODE -ne 0) { throw 'Not installed' }
    }
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'OwO! Git Agent (Community).lnk'
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    Write-Host "The shortcut starts '$($link.TargetPath)' $($link.Arguments)"
    $folder = Split-Path $link.TargetPath

    # The menu, the taskbar and Explorer take the picture out of the file.
    Add-Type -AssemblyName System.Drawing
    function Get-Picture($file) {
        $stream = New-Object System.IO.MemoryStream
        [System.Drawing.Icon]::ExtractAssociatedIcon($file).ToBitmap().Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
        [Convert]::ToBase64String($stream.ToArray())
    }
    $ours = Get-Picture (Join-Path $folder 'owo-git-agent.exe')
    if ($ours -eq (Get-Picture $claude)) { [void]$wrong.Add('The program has no icon') }
    foreach ($name in 'owo-git-agent-start.exe', 'window\owo-git-agent-window.exe') {
        if ($ours -ne (Get-Picture (Join-Path $folder $name))) { [void]$wrong.Add("Another icon: $name") }
    }

    $paths = $env:PATH
    Watch-Step 'Without Git' {
        $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
        if (Get-Command git -ErrorAction SilentlyContinue) { throw 'There is still a Git' }
        Start-Process $shortcut
        $script:said = $null
        try {
            Wait-Until 'the message' 60 {
                $script:said = [Watch]::CloseBox('OwO! Git Agent (Community)', $true)
                if ($null -eq $script:said -and -not $Setup) {
                    $script:said = [Watch]::CloseBox('OwO! Git Agent (Community)')
                }
                $null -ne $script:said
            }
        }
        catch { [void]$wrong.Add('No message although there is no Git') }
        $env:PATH = $paths
        Start-Sleep -Seconds 3
    }
    Write-Host "The message: $script:said"
    if ($script:said -notlike '*Git*') { [void]$wrong.Add('The message does not say where to get Git') }
    if (Get-Process 'owo-git-agent*' -ErrorAction SilentlyContinue) { [void]$wrong.Add('Something still runs after the message was closed') }

    Watch-Step 'First start' {
        Start-Process $shortcut
        Wait-Until 'the service' 60 { Test-Service $older }
        foreach ($name in 'one', 'two') { [void](Invoke-Service 'Post' '/links' @{ path = (Join-Path $world $name) }) }
        [void](Invoke-Service 'Get' '/projects/summaries')
        # Whoever has no keys yet: GnuPG starts a helper that needs its libraries.
        try { [void](Invoke-Service 'Get' '/signing') } catch { [void]$wrong.Add("The keys for signing cannot be read: $($_.ErrorDetails.Message)") }
        # The stand-in says nothing, so this may be an error.
        try { [void](Invoke-Service 'Get' '/plans?refresh=true') } catch { Write-Host "Plans: $_" }
        # The entry has to be gone at the end.
        if (-not (Invoke-Service 'Put' '/autostart' @{ on = $true }).on) { throw 'It does not start with the system' }
        Wait-Window
        Start-Sleep -Seconds 8
    }
    if (-not (Test-Path $env:OWO_TEST_CALLED)) { throw 'The agent was never asked, so this proves nothing about it.' }

    Watch-Step 'Second start' {
        Start-Process $shortcut
        Start-Sleep -Seconds 4
    }

    # A pin in the taskbar can know this file only, and begins in its folder. The
    # installation below has to replace that folder.
    Watch-Step 'From the file of the window' {
        [void](Invoke-Service 'Post' '/quit' @{})
        Wait-Until 'the end of the service' 30 { -not (Test-Service) }
        $window = Join-Path $folder 'window'
        Start-Process (Join-Path $window 'owo-git-agent-window.exe') -WorkingDirectory $window
        try { Wait-Until 'the service' 60 { Test-Service } } catch { [void]$wrong.Add('The file of the window does not start the program') }
        Start-Sleep -Seconds 4
    }

    $before = Get-ServiceProcess
    Watch-Step 'Installed again while it runs' {
        if ($Setup) {
            if (-not (Test-Service $older)) { throw 'The older program is not running' }
            Invoke-Setup '/VERYSILENT'
            [void](Get-RegisteredUninstaller $folder)
        }
        else {
            # Not in this console: what the program starts would hold on to its output.
            $words = "install --shell `"$(Join-Path $Package 'window')`""
            $done = Start-Process $program $words -PassThru -WindowStyle Hidden
            [void]$done.Handle
            if (-not $done.WaitForExit(120000)) { throw 'The installation does not end' }
            if ($done.ExitCode -ne 0 -and -not $OnlyShow) { throw "Not installed: $($done.ExitCode)" }
        }
        Wait-Until 'the service' 60 { Test-Service $version }
        if (-not $OnlyShow) { Wait-Window }
        Start-Sleep -Seconds 4
    }
    $after = Get-ServiceProcess
    Write-Host "The service was process $before and is process $after"
    if ($before -eq $after) { [void]$wrong.Add('The old service still runs after an installation') }

    # Keep snapshots of real settings and project data across the uninstall.
    if ($Setup) {
        Watch-Step 'Installation with a progress window (/SILENT)' {
            Invoke-Setup '/SILENT'
            Wait-Until 'the installed service' 60 { Test-Service $version }
            Wait-Window
        }
        $settings = Invoke-Service 'Get' '/settings'
        $settings.fetch_minutes = 60
        [void](Invoke-Service 'Put' '/settings' $settings)
        $dataFiles = @('settings.json', 'projects.json') | ForEach-Object { Join-Path $env:OWO_GIT_AGENT_HOME $_ }
        $kept = Get-FileHash -LiteralPath $dataFiles
    }

    # While it runs. The registered command runs the launcher being removed.
    Watch-Step 'Removed' {
        if ($Setup) {
            $command = Get-RegisteredUninstaller $folder
            if ($command -notmatch '^"([^"]+)" (.+)$') { throw 'Cannot read the uninstall command' }
            $done = Start-Process -FilePath $Matches[1] -ArgumentList $Matches[2] -PassThru
        }
        else {
            $done = Start-Process (Join-Path $folder 'owo-git-agent.exe') 'uninstall' -PassThru -WindowStyle Hidden
        }
        [void]$done.Handle
        # A message waits for a click. What it says is the reason, so it has to end up here.
        $end = (Get-Date).AddSeconds(120)
        while (-not $done.WaitForExit(200)) {
            if ((Get-Date) -gt $end) { throw 'Removing it does not end' }
            $box = [Watch]::CloseBox('OwO! Git Agent (Community)')
            if ($null -eq $box) { continue }
            [void]$wrong.Add("A message while removing it: $box")
            Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -like "$folder\*" } |
                ForEach-Object { Write-Host "Still runs from there: $($_.ProcessId) $($_.CommandLine)" }
        }
        if ($done.ExitCode -ne 0) { [void]$wrong.Add("Not removed: $($done.ExitCode)") }
        Start-Sleep -Seconds 3
    }
    $left = @($folder, $shortcut, (Join-Path ([Environment]::GetFolderPath('Startup')) 'OwO! Git Agent (Community).lnk')) | Where-Object { Test-Path -LiteralPath $_ }
    foreach ($place in $left) { [void]$wrong.Add("Still there: $place"); Get-ChildItem -Recurse -LiteralPath $place | Select-Object -First 20 | Out-Host }
    foreach ($process in Get-Process 'owo-git-agent*' -ErrorAction SilentlyContinue) { [void]$wrong.Add("Still runs: $($process.Name)") }
    if ($Setup) {
        if (Test-Path -LiteralPath $registration) { [void]$wrong.Add('The Installed apps entry was left behind') }
        foreach ($file in $kept) {
            if (-not (Test-Path -LiteralPath $file.Path) -or (Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) {
                [void]$wrong.Add("Data was changed or removed: $($file.Path)")
            }
        }
    }
}
finally {
    if (Test-Service) { [void](Invoke-Service 'Post' '/quit' @{}) }
    Get-Process 'owo-git-agent-window' -ErrorAction SilentlyContinue | Stop-Process -Force
    Wait-Until 'the end' 90 { -not (Get-Process 'owo-git-agent' -ErrorAction SilentlyContinue) }
    # Only if something went wrong before.
    if (Test-Path -LiteralPath "$env:LOCALAPPDATA\Programs\OwO! Git Agent") { & $program uninstall }
    Remove-Item "$env:LOCALAPPDATA\Temp\owo-git-agent-*.old" -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $world -ErrorAction SilentlyContinue
}

if ($wrong.Count -gt 0) {
    Write-Host "`nWrong:`n$($wrong -join "`n")"
    if (-not $OnlyShow) { exit 1 }
}
exit 0
