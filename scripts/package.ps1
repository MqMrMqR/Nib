param([string]$Wix = 'wix', [string]$OutputDir = 'dist')
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Run the packaging script on x64 Windows.' }
    $version = (Get-Content Cargo.toml | Select-String '^version = "(.+)"$').Matches[0].Groups[1].Value
    cargo build --release --locked
    if ($LASTEXITCODE) {throw 'Rust build failed'}
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
    Copy-Item -LiteralPath target/release/nib.exe -Destination $OutputDir/Nib.exe -Force
    & $Wix extension add WixToolset.UI.wixext/4.0.6
    if ($LASTEXITCODE) {throw 'WiX UI extension not available'}
    & $Wix build scripts/Nib.wxs -ext WixToolset.UI.wixext -arch x64 -d "Version=$version" -out $OutputDir/Nib-Setup-x64.msi
    if ($LASTEXITCODE) {throw 'MSI build failed'}
    Compress-Archive -Path $OutputDir/Nib.exe,Quickstart.md -DestinationPath $OutputDir/Nib-Portable-x64.zip -Force
    Get-FileHash -Algorithm SHA256 -LiteralPath $OutputDir/Nib.exe,$OutputDir/Nib-Setup-x64.msi,$OutputDir/Nib-Portable-x64.zip |
        ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)" } |
        Set-Content -Encoding ascii -LiteralPath $OutputDir/SHA256SUMS.txt
} finally { Pop-Location }
