# Takes pictures of the shared library at work, without any game. The first run builds a player, which takes minutes. Later runs take seconds.
param(
    [Parameter(Mandatory)] [string] $Native,
    [string] $Unity = "C:\Program Files\Unity\Hub\Editor\2022.3.22f1\Editor\Unity.exe",
    [string] $Work = "$PSScriptRoot\..\build\tests"
)
$ErrorActionPreference = "Stop"
$library = "$Work\library"
$project = "$Work\project"
$player = "$project\Host"

dotnet build "$PSScriptRoot\..\Sona.Unity" -c Release -f netstandard2.1 -v quiet --artifacts-path $library
if ($LASTEXITCODE) { exit 1 }
$assembly = (Get-ChildItem "$library\bin\Sona.Unity" -Recurse -Filter Sona.Unity.dll)[0].FullName

$code = "$PSScriptRoot\Host.cs", "$PSScriptRoot\..\GameLook.cs"
$sources = Get-FileHash ($code + "$PSScriptRoot\BuildHost.cs") | ForEach-Object Hash | Out-String
if (-not (Test-Path "$player\Host.exe") -or (Get-Content "$Work\built.txt" -Raw -ErrorAction Ignore) -ne $sources) {
    New-Item "$project\Assets\Editor", "$project\Packages", "$project\ProjectSettings" -ItemType Directory -Force | Out-Null
    '{"dependencies":{"com.unity.modules.animation":"1.0.0","com.unity.modules.assetbundle":"1.0.0","com.unity.modules.imageconversion":"1.0.0","com.unity.textmeshpro":"3.0.6","com.unity.ugui":"1.0.0"}}' | Set-Content "$project\Packages\manifest.json"
    "m_EditorVersion: 2022.3.22f1" | Set-Content "$project\ProjectSettings\ProjectVersion.txt"
    "-langversion:10 -nowarn:8632" | Set-Content "$project\Assets\csc.rsp"
    Copy-Item ($code + $assembly) "$project\Assets"
    Copy-Item "$PSScriptRoot\BuildHost.cs" "$project\Assets\Editor"
    # The letters of TextMeshPro are a package inside its package, with a folder for every file.
    $letters = "package/Package Resources/TMP Essential Resources.unitypackage"
    $tar = "$env:SystemRoot\System32\tar.exe"
    New-Item "$Work\letters" -ItemType Directory -Force | Out-Null
    & $tar -xzf "$(Split-Path $Unity)\Data\Resources\PackageManager\Editor\com.unity.textmeshpro-3.0.6.tgz" -C $Work $letters
    & $tar -xzf "$Work\$letters" -C "$Work\letters"
    foreach ($file in Get-ChildItem "$Work\letters" -Directory | Where-Object { Test-Path "$($_.FullName)\asset" }) {
        $target = "$project\$(Get-Content "$($file.FullName)\pathname" -First 1)"
        New-Item (Split-Path $target) -ItemType Directory -Force | Out-Null
        Copy-Item "$($file.FullName)\asset" $target
        Copy-Item "$($file.FullName)\asset.meta" "$target.meta"
    }
    $editor = Start-Process $Unity "-batchmode -projectPath `"$project`" -executeMethod BuildHost.Run -logFile `"$Work\editor.log`"" -Wait -PassThru
    if ($editor.ExitCode) { throw "Unity could not build the player, see $Work\editor.log" }
    $sources | Set-Content "$Work\built.txt" -NoNewline
}

Copy-Item $assembly, $Native "$player\Host_Data\Managed"
$env:SONA_HOME = "$Work\home"
New-Item "$Work\pictures" -ItemType Directory -Force | Out-Null
$failed = 0
foreach ($crowd in $null, 1) {
    foreach ($language in "en", "ru") {
        foreach ($height in 1080, 720) {
            Remove-Item $env:SONA_HOME -Recurse -ErrorAction Ignore
            Copy-Item "$PSScriptRoot\..\..\..\avatars\pip" (New-Item "$env:SONA_HOME\avatars" -ItemType Directory) -Recurse
            $name = "$(if ($crowd) { "crowd" } else { "pip" })-$language-$height"
            $env:SONA_CROWD = $crowd
            $env:SONA_LANGUAGE = $language
            $env:SONA_PICTURES = "$Work\pictures\$name"
            $run = Start-Process "$player\Host.exe" "-batchmode -screen-width $($height * 16 / 9) -screen-height $height -logFile `"$Work\$name.log`"" -Wait -PassThru
            Select-String "$Work\$name.log" -Pattern "^(avatar|row|check|Sona is off|\w*Exception)" | ForEach-Object { "$name $($_.Line)" }
            if ($run.ExitCode) { $failed++ }
        }
    }
}
Write-Output "$failed failed, pictures: $Work\pictures"
exit $failed
