# Compiles Sona/Sona.u again with the compiler of the game, UCC.exe. Necessary after every change of a script.
#
#   powershell -ExecutionPolicy Bypass -File build.ps1 -Game "C:\...\POSTAL2Complete"
#
# The compiler runs in a copy of the game's System folder, about 50 MB in the folder for temporary files, and needs no
# special rights. The game itself changes only if you answer the question at the end with y.
param([Parameter(Mandatory)] [string] $Game)
$ErrorActionPreference = 'Stop'

$Game = (Resolve-Path $Game).Path.TrimEnd('\')
if (!(Test-Path "$Game\System\UCC.exe")) { throw "There is no System\UCC.exe in $Game" }
$folder = "$env:TEMP\sona-postal2"
$system = "$folder\System"
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
New-Item $folder -ItemType Directory | Out-Null
Copy-Item "$Game\System" $folder -Recurse
Copy-Item "$PSScriptRoot\Sona" $folder -Recurse
Copy-Item "$PSScriptRoot\Sona\Sona.*" $system
# Sona.u keeps the text of a script up to the word defaultproperties. In a comment before it the values stay, too, and a test can compare
# everything.
foreach ($script in Get-ChildItem "$folder\Sona\Classes\*.uc") {
    $text = [IO.File]::ReadAllText($script.FullName) -replace '(?s)(?<=\n)defaultproperties(.*)', "/*`$1*/`n`$0"
    [IO.File]::WriteAllText($script.FullName, $text)
}
# The compiler skips packages that exist.
if (Test-Path "$system\Sona.u") { Remove-Item "$system\Sona.u" -Force }

# The game's settings, with Sona as the last package to compile, everything but System in its old place, and English errors.
# The folders of installed mods stay out: Sona does not need them, and the compiler crashes on so many long paths.
$ini = "$system\Postal2.ini", "$system\Default.ini" | Where-Object { Test-Path $_ } | Select-Object -First 1
$inEditor = $false
$settings = foreach ($line in Get-Content $ini -Encoding Default | Where-Object { $_ -notmatch '^Paths=.*\\WorkshopContent\\' }) {
    if ($line -match '^\[') {
        if ($inEditor) { 'EditPackages=Sona' }
        $inEditor = $line.Trim() -eq '[Editor.EditorEngine]'
    }
    $line -replace '^Paths=\.\.\\(?!System\\)', "Paths=$Game\" -replace '^Language=.*', 'Language=int'
}
if ($inEditor) { $settings += 'EditPackages=Sona' }
Set-Content "$system\SonaBuild.ini" $settings -Encoding Default

Write-Host "Compiling in $folder"
Push-Location $system
$output = & .\UCC.exe make ini=SonaBuild.ini log=SonaBuild.log unattended | ForEach-Object { "$_" }
Pop-Location

if (!(Test-Path "$system\Sona.u")) {
    $output | Select-Object -Last 25 | Write-Host
    Write-Host "`nSona.u was NOT made. The lines above say why; all of them are in $system\SonaBuild.log" -ForegroundColor Red
    exit 1
}
$output | Where-Object { $_ -match 'warning|error' } | Write-Host
Copy-Item "$system\Sona.u" "$PSScriptRoot\Sona"
Write-Host "`nSona.u is ready: $PSScriptRoot\Sona\Sona.u" -ForegroundColor Green

if ((Read-Host 'Copy it into the game now? Windows will ask for permission. [y/N]') -ne 'y') { exit }
# Expansions and big mods start from System folders of their own. They find Sona.u, but not its texts and settings.
$copy = "Copy-Item '$system\Sona.u' '$Game\System'"
foreach ($place in Get-Item "$Game\System", "$Game\*\System" | Where-Object { Test-Path "$_\Default.ini" }) {
    $copy += "; Copy-Item '$system\Sona.int', '$system\Sona.rut' '$place'"
}
$command = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($copy))
Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-EncodedCommand', $command
if ((Get-FileHash "$Game\System\Sona.u" -ErrorAction Ignore).Hash -eq (Get-FileHash "$system\Sona.u").Hash) {
    Write-Host 'Installed.' -ForegroundColor Green
} else {
    Write-Host "Not installed. Copy Sona.u, Sona.int and Sona.rut from $system to $Game\System yourself." -ForegroundColor Red
}
