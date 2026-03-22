$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = Join-Path $env:WINDIR "Microsoft.NET\Framework64\v4.0.30319\csc.exe"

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
        Get-Process -Name MailCopier -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 500
        Copy-Item MailCopier.exe (Join-Path $installDir "MailCopier.exe") -Force
        Copy-Item Uninstaller.exe (Join-Path $installDir "Uninstaller.exe") -Force
        Copy-Item icon.ico (Join-Path $installDir "icon.ico") -Force
        Copy-Item icon.png (Join-Path $installDir "icon.png") -Force
    }

    Get-Item MailCopier.exe, Uninstaller.exe, MailCopier-Setup.exe |
        Select-Object Name, @{N="FileVersion";E={$_.VersionInfo.FileVersion}}, Length
}
finally {
    Pop-Location
}
