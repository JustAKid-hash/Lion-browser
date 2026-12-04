param(
    [ValidateSet("debug", "release")]
    [string]$Configuration = "debug"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Push-Location $root
try {
    if ($Configuration -eq "release") {
        cargo build -p lion-gdext --release
    } else {
        cargo build -p lion-gdext
    }
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed"
    }

    $dll = Join-Path $root "target\$Configuration\lion_gdext.dll"
    if (-not (Test-Path $dll)) {
        throw "expected $dll"
    }

    $bin = Join-Path $root "godot\bin"
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    Copy-Item $dll (Join-Path $bin "lion_gdext.dll") -Force
    Write-Host "lion_gdext.dll -> godot\bin ($Configuration)"
}
finally {
    Pop-Location
}
