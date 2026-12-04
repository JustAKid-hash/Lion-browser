$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$godot = if ($env:LION_GODOT) { $env:LION_GODOT } else { "C:\Tools\Godot\Godot_v4.7.2-stable_win64_console.exe" }

& (Join-Path $PSScriptRoot "build.ps1") -Configuration debug
if (-not (Test-Path $godot)) {
    throw "Godot not found at $godot. Set LION_GODOT to the console executable."
}

& $godot --path (Join-Path $root "godot") -- --shot
if ($LASTEXITCODE -ne 0) {
    throw "Godot exited with $LASTEXITCODE"
}

$shot = Join-Path $root "godot\screenshot.png"
if (Test-Path $shot) {
    Write-Host "screenshot: $shot"
} else {
    throw "no screenshot produced"
}
