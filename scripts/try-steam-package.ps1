# Starts a Windows package where nobody sees or hears it: once as a player does, and played by the bot, below and above, at
# sixty frames a second.
# Only inside a window station of its own (Start-IsolatedProcess.ps1). Nothing is started unless it is certain that it will be silent.
param([Parameter(Mandatory=$true)][string]$Game, [Parameter(Mandatory=$true)][string]$Out, [int]$Seconds = 10)
$ErrorActionPreference = 'Stop'
$log = Join-Path $Out 'result.txt'
try {
    $home_ = Join-Path $Out 'data\Gem Dungeon'
    [void][IO.Directory]::CreateDirectory($home_)
    $file = Join-Path $home_ 'settings.txt'
    [IO.File]::WriteAllText($file, 'set1 volume=0 music=0')
    if ([IO.File]::ReadAllText($file) -ne 'set1 volume=0 music=0') { throw 'the setting that mutes it is not there' }
    $env:APPDATA = Join-Path $Out 'data'
    $exe = Join-Path $Game 'Gem Dungeon.exe'
    $p = Start-Process $exe -PassThru -WorkingDirectory $Game
    $null = $p.Handle
    Start-Sleep 15
    $p.Refresh()
    if ($p.HasExited) { throw "the title page ended by itself, code $($p.ExitCode)" }
    [IO.File]::WriteAllText($log, "title: stands after 15 s, $([int]($p.WorkingSet64 / 1MB)) MB, Steam's library in it: $(@($p.Modules | Where-Object ModuleName -eq 'steam_api64.dll').Count)`r`n")
    Stop-Process -Id $p.Id
    foreach ($where in '--dungeon', '--yard') {
        $said = Join-Path $Out "bot$where.txt"
        $p = Start-Process $exe "--autoplay $Seconds --paced $where" -PassThru -WorkingDirectory $Game -RedirectStandardOutput $said
        $null = $p.Handle
        if (-not $p.WaitForExit(90000)) { Stop-Process -Id $p.Id; throw 'the bot did not end' }
        [IO.File]::AppendAllText($log, "bot ${where}: code $($p.ExitCode)`r`n" + [IO.File]::ReadAllText($said))
    }
} catch { [IO.File]::AppendAllText($log, "STOPPED: $_`r`n"); exit 1 }
