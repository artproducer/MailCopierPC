$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"

function Stop-MailCopierProcesses {
    for ($pass = 0; $pass -lt 4; $pass++) {
        $processes = Get-Process -Name MailCopier -ErrorAction SilentlyContinue
        if (-not $processes) {
            return
        }

        $processes | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 500
    }
}

function Wait-FileReleased {
    param(
        [string]$Path,
        [int]$TimeoutMs = 10000
    )

    if (-not (Test-Path $Path)) {
        return
    }

    $deadline = [DateTime]::UtcNow.AddMilliseconds($TimeoutMs)
    while ([DateTime]::UtcNow -le $deadline) {
        try {
            $stream = [System.IO.File]::Open(
                $Path,
                [System.IO.FileMode]::Open,
                [System.IO.FileAccess]::ReadWrite,
                [System.IO.FileShare]::None)

            $stream.Dispose()
            return
        }
        catch {
            Start-Sleep -Milliseconds 250
        }
    }

    throw "El archivo sigue en uso: $Path"
}

function Copy-WithRetry {
    param(
        [string]$Source,
        [string]$Destination
    )

    $lastError = $null
    for ($attempt = 0; $attempt -lt 8; $attempt++) {
        try {
            Wait-FileReleased -Path $Destination -TimeoutMs 1500
            Copy-Item $Source $Destination -Force
            return
        }
        catch {
            $lastError = $_
            Stop-MailCopierProcesses
            Start-Sleep -Milliseconds 500
        }
    }

    throw $lastError
}

if (-not (Test-Path $csc)) {
    $csc = Join-Path $env:WINDIR "Microsoft.NET\Framework\v4.0.30319\csc.exe"
}

if (-not (Test-Path $csc)) {
    throw "No se encontro csc.exe en .NET Framework v4.0.30319."
}

Push-Location $repoRoot
try {
    & $csc /nologo /target:winexe /out:MailCopier.exe `
        /win32icon:icon.ico `
        /r:System.Windows.Forms.dll `
        /r:System.Drawing.dll `
        MailCopier.cs

    & $csc /nologo /target:winexe /out:Uninstaller.exe `
        /win32icon:icon.ico `
        /r:System.Windows.Forms.dll `
        /r:System.Drawing.dll `
        Installer\MailCopierUninstaller.cs

    & $csc /nologo /target:winexe /out:MailCopier-Setup.exe `
        /win32icon:icon.ico `
        /r:System.Windows.Forms.dll `
        /r:System.Drawing.dll `
        /resource:MailCopier.exe,MailCopier.exe `
        /resource:Uninstaller.exe,Uninstaller.exe `
        /resource:icon.ico,icon.ico `
        /resource:icon.png,icon.png `
        Installer\MailCopierSetup.cs

    $installDir = Join-Path $env:LOCALAPPDATA "MailCopier"
    if (Test-Path $installDir) {
        Stop-MailCopierProcesses
        Copy-WithRetry MailCopier.exe (Join-Path $installDir "MailCopier.exe")
        Copy-WithRetry Uninstaller.exe (Join-Path $installDir "Uninstaller.exe")
        Copy-WithRetry icon.ico (Join-Path $installDir "icon.ico")
        Copy-WithRetry icon.png (Join-Path $installDir "icon.png")
    }

    Get-Item MailCopier.exe, Uninstaller.exe, MailCopier-Setup.exe |
        Select-Object Name, @{N="FileVersion";E={$_.VersionInfo.FileVersion}}, Length
}
finally {
    Pop-Location
}
