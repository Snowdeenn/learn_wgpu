$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build --release --locked -p learn_wgpu
    if ($LASTEXITCODE -ne 0) { throw 'Compilation Windows échouée.' }
    $destination = Join-Path (Get-Location) 'dist/windows-x86_64'
    New-Item -ItemType Directory -Force -Path $destination | Out-Null
    Copy-Item -LiteralPath 'target/release/learn_wgpu.exe' -Destination $destination -Force
    Copy-Item -LiteralPath 'assets' -Destination $destination -Recurse -Force
    Copy-Item -LiteralPath 'PACKAGING.md' -Destination $destination -Force
    Compress-Archive -Path $destination -DestinationPath 'dist/windows-x86_64.zip' -Force
    Write-Output "Package Windows : $destination"
} finally {
    Pop-Location
}
