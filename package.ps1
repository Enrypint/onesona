# Builds what players download: one archive per game, laid out like the folder of the game, the sample avatars, and the program that
# carries all of these and installs them.
#
#   powershell -ExecutionPolicy Bypass -File package.ps1 -Output downloads
#
# Two mods need files that belong to others, so GitHub cannot build them. They are left out unless you name:
#   -ZomboidGame <folder with projectzomboid.jar> -ZombieBuddy <path of ZombieBuddy.jar>
#   -PostalPackage <path of Sona.u>, which games/postal2/build.ps1 makes
param(
    [string] $Output = 'downloads',
    # One folder per platform with the engine's library, such as windows-x64/sona_native.dll. Otherwise it is built for this computer.
    [string] $Natives,
    [string] $ZomboidGame, [string] $ZombieBuddy, [string] $PostalPackage
)
$ErrorActionPreference = 'Stop'

function Full([string] $path) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($path) }
# Takes no named parameters, because PowerShell would read a `-p` for the program as one of them.
function Run {
    $program, $rest = $args
    & $program @rest
    if ($LASTEXITCODE) { throw "$args failed" }
}
# Copies files to their places in a new archive. `$layout` names a source and the folder it goes to.
function Pack([string] $name, [array] $layout) {
    $folder = "$work\$name"
    foreach ($entry in $layout) {
        New-Item "$folder\$($entry[1])" -ItemType Directory -Force | Out-Null
        Copy-Item $entry[0] "$folder\$($entry[1])" -Recurse
    }
    Compress-Archive "$folder\*" "$Output\onesona-$name-$version.zip"
}

if ($ZomboidGame) { $ZomboidGame = Full $ZomboidGame; $ZombieBuddy = Full $ZombieBuddy }
if ($PostalPackage) { $PostalPackage = Full $PostalPackage }
$Output = Full $Output
$work = "$Output\work"
if (Test-Path $Output) { throw "$Output exists already" }
New-Item $work -ItemType Directory | Out-Null
if ($Natives) { $Natives = Full $Natives }
Set-Location $PSScriptRoot
$version = [regex]::Match((Get-Content Cargo.toml -Raw), 'version = "(.+?)"').Groups[1].Value
$release = if ($env:CARGO_TARGET_DIR) { "$env:CARGO_TARGET_DIR\release" } else { "$PSScriptRoot\target\release" }

# Keeps the names of this computer's folders out of the programs.
$cargo = if ($env:CARGO_HOME) { Full $env:CARGO_HOME } else { "$HOME\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$PSScriptRoot=onesona" -join [char]0x1f
$env:CC_SHELL_ESCAPED_FLAGS = '1'
$env:CFLAGS = "'/d1trimfile:$cargo\'"

$replacers = 'deadlock', 'left4dead2', 'half-life2', 'portal2', 'black-mesa'
$programs = @('cli', 'garrysmod', 'postal2') + $replacers | ForEach-Object { '-p', "sona-$_" }
if (!$Natives) { $programs += '-p', 'sona-native' }
Run cargo build --release --locked @programs
if (!$Natives) {
    $Natives = "$work\natives"
    New-Item "$Natives\windows-x64" -ItemType Directory | Out-Null
    Copy-Item "$release\sona_native.dll" "$Natives\windows-x64"
}
$engine = "$Natives\windows-x64\sona_native.dll"

foreach ($avatar in 'pip', 'rusk') { Run "$release\sona.exe" build "avatars\$avatar" --output "$Output\$avatar.sona" }

Run games\minecraft\gradlew.bat --no-daemon -p games\minecraft build "-Pnatives=$Natives"
Copy-Item "games\minecraft\build\libs\sona-minecraft-$version.jar" "$Output\onesona-minecraft-$version.jar"

$bepInEx = 'BepInEx\plugins\Sona'
$mods = @{
    bonelab           = 'Bonelab', 'net6.0', 'Mods', 'UserLibs'
    'schedule-one'    = 'ScheduleOne', 'net6.0', 'Mods', 'UserLibs'
    megabonk          = 'Megabonk', 'net6.0', $bepInEx, $bepInEx
    'lethal-company'  = 'LethalCompany', 'netstandard2.1', $bepInEx, $bepInEx
    repo              = 'Repo', 'netstandard2.1', $bepInEx, $bepInEx
    peak              = 'Peak', 'netstandard2.1', $bepInEx, $bepInEx
    'content-warning' = 'ContentWarning', 'netstandard2.1', $bepInEx, $bepInEx
    valheim           = 'Valheim', 'netstandard2.1', $bepInEx, $bepInEx
}
foreach ($game in $mods.Keys) {
    $assembly, $framework, $forMod, $forLibraries = $mods[$game]
    Run dotnet build --disable-build-servers -c Release "games\$game"
    $built = "games\$game\bin\Release\$framework"
    Pack $game @(("$built\Sona.$assembly.dll", $forMod), ("$built\Sona.Unity.dll", $forLibraries), ($engine, $forLibraries))
}

Pack garrysmod @(('games\garrysmod\addon\*', 'garrysmod\addons\sona'), ("$release\gmcl_sona_win64.dll", 'garrysmod\lua\bin'))
foreach ($game in $replacers) { Pack $game @(, ("$release\sona-$game.exe", '.')) }
if ($PostalPackage) {
    Pack postal2 @(("$release\sona-postal2.exe", '.'), ($PostalPackage, 'System'), ('games\postal2\Sona\Sona.*', 'System'))
}
if ($ZomboidGame) {
    Run games\project-zomboid\gradlew.bat --no-daemon -p games\project-zomboid build "-Pnatives=$Natives" "-Pgame=$ZomboidGame" "-PzombieBuddy=$ZombieBuddy"
    Pack project-zomboid @(, ('games\project-zomboid\build\Sona', 'mods'))
}

$env:ONESONA_DOWNLOADS = $Output
Run npm --prefix studio ci
Run npm --prefix studio run build:app
Run cargo build --release --locked --manifest-path app\Cargo.toml -p onesona --features tauri/custom-protocol
Copy-Item "$(if ($env:CARGO_TARGET_DIR) { $release } else { 'app\target\release' })\Onesona.exe" $Output

Remove-Item $work -Recurse
Get-ChildItem $Output | Format-Table Name, Length
