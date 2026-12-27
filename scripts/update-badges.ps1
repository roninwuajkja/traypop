# Regenerates the self-hosted SVG badges used by README.md so they never
# depend on a third-party badge service (shields.io is unreachable from some
# networks and left the release/downloads badges broken).
param(
    [string]$Repo = "roninwuajkja/traypop",
    [string]$OutDir = (Join-Path $PSScriptRoot "..\docs\badges")
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.Drawing

$OutDir = [System.IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$bmp = New-Object System.Drawing.Bitmap 1, 1
$g = [System.Drawing.Graphics]::FromImage($bmp)
$badgeFont = New-Object System.Drawing.Font("Verdana", 11.0, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$format = [System.Drawing.StringFormat]::GenericTypographic

function Measure-BadgeText([string]$Text) {
    return [int][math]::Ceiling($g.MeasureString($Text, $badgeFont, 2000, $format).Width)
}

function New-BadgeSvg {
    param([string]$Label, [string]$Message, [string]$Color, [string]$FileName)
    $lw = (Measure-BadgeText $Label) + 10
    $mw = (Measure-BadgeText $Message) + 10
    $w = $lw + $mw
    $lab = [System.Security.SecurityElement]::Escape($Label)
    $msg = [System.Security.SecurityElement]::Escape($Message)
    $aria = [System.Security.SecurityElement]::Escape("$Label`: $Message")
    $lx = [int](($lw / 2) * 10)
    $mx = [int](($lw + $mw / 2) * 10)
    $ltl = ($lw - 10) * 10
    $mtl = ($mw - 10) * 10
    $svg = @"
<svg xmlns="http://www.w3.org/2000/svg" width="$w" height="20" role="img" aria-label="$aria">
  <title>$aria</title>
  <linearGradient id="s" x2="0" y2="100%">
    <stop offset="0" stop-color="#bbb" stop-opacity=".1"/>
    <stop offset="1" stop-opacity=".1"/>
  </linearGradient>
  <clipPath id="r">
    <rect width="$w" height="20" rx="3" fill="#fff"/>
  </clipPath>
  <g clip-path="url(#r)">
    <rect width="$lw" height="20" fill="#555"/>
    <rect x="$lw" width="$mw" height="20" fill="$Color"/>
    <rect width="$w" height="20" fill="url(#s)"/>
  </g>
  <g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" text-rendering="geometricPrecision" font-size="110" font-weight="600">
    <text aria-hidden="true" x="$lx" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)" textLength="$ltl">$lab</text>
    <text x="$lx" y="140" transform="scale(.1)" fill="#fff" textLength="$ltl">$lab</text>
    <text aria-hidden="true" x="$mx" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)" textLength="$mtl">$msg</text>
    <text x="$mx" y="140" transform="scale(.1)" fill="#fff" textLength="$mtl">$msg</text>
  </g>
</svg>
"@
    $path = Join-Path $OutDir $FileName
    [System.IO.File]::WriteAllText($path, $svg + "`n", [System.Text.UTF8Encoding]::new($false))
    Write-Host "wrote $FileName ($Label`: $Message, ${w}x20)"
}

# Latest release and total downloads from the GitHub API.
$headers = @{ "User-Agent" = "traypop-badges"; "Accept" = "application/vnd.github+json" }
$token = $env:GH_TOKEN
if (-not $token) { $token = $env:GITHUB_TOKEN }
if ($token) { $headers["Authorization"] = "Bearer $token" }

$releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=100" -Headers $headers
$latest = $releases | Where-Object { -not $_.draft -and -not $_.prerelease } | Select-Object -First 1
if (-not $latest) { throw "No published release found for $Repo" }
$totalDownloads = 0
foreach ($release in $releases) {
    foreach ($asset in $release.assets) { $totalDownloads += [int]$asset.download_count }
}

New-BadgeSvg -Label "release" -Message $latest.tag_name -Color "#21877b" -FileName "release.svg"
New-BadgeSvg -Label "downloads" -Message "$totalDownloads" -Color "#21877b" -FileName "downloads.svg"
New-BadgeSvg -Label "Rust" -Message "1.95+" -Color "#b75229" -FileName "rust.svg"
New-BadgeSvg -Label "license" -Message "MIT" -Color "#526577" -FileName "license.svg"

$bmp.Dispose()
$g.Dispose()
