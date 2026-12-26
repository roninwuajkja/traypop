# Construye el instalador de traypop con Inno Setup 6 y genera su SHA-256.
# Uso (desde cualquier carpeta):
#   pwsh -File scripts\build-installer.ps1
#   pwsh -File scripts\build-installer.ps1 -SkipCargo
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

& $Iscc "/DAppVersion=$version" 'installer\traypop.iss'
if ($LASTEXITCODE -ne 0) { throw 'ISCC falló' }

$setup = "dist\traypop-$version-windows-x86_64-setup.exe"
if (-not (Test-Path $setup)) { throw "No se generó $setup" }
$hash = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
$sumFile = "$setup.sha256"
"$hash  traypop-$version-windows-x86_64-setup.exe" | Set-Content -Path $sumFile -Encoding ascii -NoNewline
Add-Content -Path $sumFile -Value "`n" -Encoding ascii -NoNewline

$size = [math]::Round((Get-Item $setup).Length / 1MB, 2)
Write-Output "Instalador: $setup ($size MB)"
Write-Output "SHA-256:    $sumFile ($hash)"
