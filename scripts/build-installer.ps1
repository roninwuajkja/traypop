# Construye el instalador (Inno Setup 6), la versión portable (ZIP) y sus SHA-256.
# Uso (desde cualquier carpeta):
#   powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1 -SkipCargo
# Requiere: cargo (si no se pasa -SkipCargo) e ISCC.exe (Inno Setup 6).

param(
    [switch]$SkipCargo,
    [string]$Iscc = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Iscc) {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    )
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $candidates += $cmd.Source }
    $Iscc = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}
if (-not $Iscc -or -not (Test-Path $Iscc)) {
    throw 'No se encontró ISCC.exe (Inno Setup 6). Instálalo con: winget install JRSoftware.InnoSetup'
}

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No se pudo leer la versión de Cargo.toml' }

if (-not $SkipCargo) {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'cargo build --release falló' }
}
if (-not (Test-Path 'target\release\traypop.exe')) { throw 'Falta target\release\traypop.exe' }

# 1) Instalador (Inno Setup)
& $Iscc "/DAppVersion=$version" 'installer\traypop.iss'
if ($LASTEXITCODE -ne 0) { throw 'ISCC falló' }
$setup = "dist\traypop-$version-windows-x86_64-setup.exe"
if (-not (Test-Path $setup)) { throw "No se generó $setup" }

# 2) Versión portable (ZIP con los archivos en la raíz)
$stage = 'dist\portable'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item 'target\release\traypop.exe' $stage
Copy-Item 'README.md', 'LICENSE', 'config.example.toml' $stage
Copy-Item 'assets\icon.ico' (Join-Path $stage 'traypop.ico')
$zip = "dist\traypop-$version-windows-x86_64-portable.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    (Resolve-Path $stage).Path,
    (Join-Path (Get-Location) $zip),
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
)
Remove-Item $stage -Recurse -Force

# 3) SHA-256 junto a cada archivo
function Write-Sum([string]$file) {
    $name = Split-Path $file -Leaf
    $hash = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText((Join-Path (Get-Location) "$file.sha256"), "$hash  $name`n", [System.Text.UTF8Encoding]::new($false))
    return $hash
}
$h1 = Write-Sum $setup
$h2 = Write-Sum $zip
$s1 = [math]::Round((Get-Item $setup).Length / 1MB, 2)
$s2 = [math]::Round((Get-Item $zip).Length / 1MB, 2)
Write-Output "Instalador: $setup ($s1 MB) sha256=$h1"
Write-Output "Portable:   $zip ($s2 MB) sha256=$h2"
