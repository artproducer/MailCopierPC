$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "No se encontro cargo en el PATH. Instala Rust (https://rustup.rs) para compilar MailCopier."
}

Push-Location $repoRoot
try {
    Write-Host "Compilando MailCopier.exe y Uninstaller.exe (release)..." -ForegroundColor Cyan
    & cargo build --release -p mailcopier -p mailcopier-uninstaller
    if ($LASTEXITCODE -ne 0) {
        throw "Error compilando mailcopier / mailcopier-uninstaller."
    }

    $releaseDir = Join-Path $repoRoot "target\release"
    $env:MAILCOPIER_PAYLOAD_DIR = $releaseDir

    Write-Host "Compilando MailCopier-Setup.exe (release)..." -ForegroundColor Cyan
    & cargo build --release -p mailcopier-setup
    if ($LASTEXITCODE -ne 0) {
        throw "Error compilando mailcopier-setup."
    }

    Copy-Item (Join-Path $releaseDir "MailCopier.exe") (Join-Path $repoRoot "MailCopier.exe") -Force
    Copy-Item (Join-Path $releaseDir "Uninstaller.exe") (Join-Path $repoRoot "Uninstaller.exe") -Force
    Copy-Item (Join-Path $releaseDir "MailCopier-Setup.exe") (Join-Path $repoRoot "MailCopier-Setup.exe") -Force

    $installDir = Join-Path $env:LOCALAPPDATA "MailCopier"
    if (Test-Path $installDir) {
        $wasRunning = @(Get-Process -Name MailCopier -ErrorAction SilentlyContinue).Count -gt 0
        if ($wasRunning) {
            Get-Process -Name MailCopier -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep -Milliseconds 500
        }

        Copy-Item (Join-Path $repoRoot "MailCopier.exe") (Join-Path $installDir "MailCopier.exe") -Force
        Copy-Item (Join-Path $repoRoot "Uninstaller.exe") (Join-Path $installDir "Uninstaller.exe") -Force
        Copy-Item (Join-Path $repoRoot "icon.ico") (Join-Path $installDir "icon.ico") -Force
        Copy-Item (Join-Path $repoRoot "icon.png") (Join-Path $installDir "icon.png") -Force

        if ($wasRunning) {
            Start-Process -FilePath (Join-Path $installDir "MailCopier.exe") -WorkingDirectory $installDir
        }
    }

    Get-Item MailCopier.exe, Uninstaller.exe, MailCopier-Setup.exe |
        Select-Object Name, @{N="FileVersion";E={$_.VersionInfo.FileVersion}}, @{N="SizeKB";E={[math]::Round($_.Length / 1KB, 1)}}
}
finally {
    Remove-Item Env:MAILCOPIER_PAYLOAD_DIR -ErrorAction SilentlyContinue
    Pop-Location
}
