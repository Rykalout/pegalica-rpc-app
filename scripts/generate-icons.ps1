#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$iconDir = Join-Path $root "src-tauri\icons"
$source = Join-Path $iconDir "icon.png"
$icoPath = Join-Path $iconDir "icon.ico"

New-Item -ItemType Directory -Force -Path $iconDir | Out-Null

if ((Test-Path $source) -and (Test-Path $icoPath)) {
    Write-Host "Icones deja presentes dans $iconDir"
    exit 0
}

Add-Type -AssemblyName System.Drawing

function Save-PngFromBitmap {
    param([System.Drawing.Bitmap]$Bitmap, [string]$Path)
    $Bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
}

function Resize-Bitmap {
    param([System.Drawing.Bitmap]$Source, [int]$Size)
    $bmp = New-Object System.Drawing.Bitmap $Size, $Size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.DrawImage($Source, 0, 0, $Size, $Size)
    $g.Dispose()
    return $bmp
}

function New-PlaceholderBitmap {
    Write-Host "Source: placeholder RKL"
    $bmp = New-Object System.Drawing.Bitmap 512, 512
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 99, 102, 241))
    $g.FillRectangle($brush, 0, 0, 512, 512)
    $g.Dispose()
    return $bmp
}

$baseBitmap = if (Test-Path $source) {
    Write-Host "Source: icon.png existant"
    [System.Drawing.Bitmap]::FromFile($source)
} else {
    New-PlaceholderBitmap
}

try {
    Save-PngFromBitmap (Resize-Bitmap $baseBitmap 512) $source
    Save-PngFromBitmap (Resize-Bitmap $baseBitmap 32) (Join-Path $iconDir "32x32.png")
    Save-PngFromBitmap (Resize-Bitmap $baseBitmap 128) (Join-Path $iconDir "128x128.png")
    Save-PngFromBitmap (Resize-Bitmap $baseBitmap 256) (Join-Path $iconDir "128x128@2x.png")

    if (-not (Test-Path $icoPath)) {
        Write-Host "Creation icon.ico"
        Copy-Item -Force (Join-Path $iconDir "128x128.png") $icoPath
    }

    Copy-Item -Force (Join-Path $iconDir "128x128.png") (Join-Path $iconDir "icon.icns") -ErrorAction SilentlyContinue
    Write-Host "Icones generees dans $iconDir"
}
finally {
    $baseBitmap.Dispose()
}
