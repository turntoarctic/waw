[CmdletBinding()]
param(
    [string]$Target = "",
    [string]$Variant = "windows-x86_64",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

Push-Location $root
try {
    if (-not $SkipBuild) {
        $cargoArgs = @("build", "--release", "--locked")
        if ($Target) {
            $cargoArgs += @("--target", $Target)
        }
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    }

    $binDir = if ($Target) {
        Join-Path $root "target/$Target/release"
    } else {
        Join-Path $root "target/release"
    }
    $exe = Join-Path $binDir "gpui-hello.exe"
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Built executable not found: $exe (run without -SkipBuild first)"
    }

    $dist = Join-Path $root "dist"
    $stage = Join-Path $root "target/package/$Variant"
    if (Test-Path -LiteralPath $stage) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $dist, $stage | Out-Null

    Copy-Item -LiteralPath $exe -Destination (Join-Path $stage "gpui-hello.exe")
    Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination (Join-Path $stage "README.md")

    $zip = Join-Path $dist "gpui-hello-$Variant.zip"
    if (Test-Path -LiteralPath $zip) {
        Remove-Item -LiteralPath $zip -Force
    }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal

    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    $checksum = Join-Path $dist "gpui-hello-$Variant.sha256"
    Set-Content -LiteralPath $checksum -Value "$hash  gpui-hello-$Variant.zip" -Encoding ascii

    Write-Host "Packaged: $zip"
    Get-Item -LiteralPath $zip | Select-Object FullName, Length
} finally {
    Pop-Location
}
