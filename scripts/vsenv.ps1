# Loads the MSVC build environment and the Rust toolchain into the current
# PowerShell session so that cargo can link. Dot-source it:
#
#     . .\scripts\vsenv.ps1
#     cargo build
#
# The Visual Studio path is discovered with vswhere when available. When the
# machine has no Windows SDK installed (link.exe cannot find kernel32.lib),
# the SDK headers and import libraries unpacked from the official NuGet
# packages under $WinsdkRoot are prepended to INCLUDE/LIB.
#
# Keep this file ASCII-only. Windows PowerShell 5.1 reads .ps1 files with the
# system ANSI code page when there is no BOM, so non-ASCII text can be
# mis-decoded and swallow a quote, which breaks parsing for every caller.

$ErrorActionPreference = 'Continue'

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) {
    $env:PATH = "$cargoBin;$env:PATH"
}

if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vswhere = "$env:ProgramFiles\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = $null
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    if (-not $vs) {
        $vs = 'C:\Program Files\Microsoft Visual Studio\2022\Community'
    }
    $devShell = Join-Path $vs 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll'
    if (Test-Path $devShell) {
        Import-Module $devShell
        Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null
    } else {
        Write-Warning "MSVC developer environment not found at $devShell; cargo may not be able to link."
    }
}

# --- Windows SDK unpacked from Microsoft.Windows.SDK.CPP(.x64) NuGet packages ---
$WinsdkRoot = if ($env:FITBOX_WINSDK) { $env:FITBOX_WINSDK } else { 'D:\fork\_toolchain\winsdk' }
$sdkIncludeRoot = Join-Path $WinsdkRoot 'sdk\c\Include'
$sdkLibRoot = Join-Path $WinsdkRoot 'sdkx64\c'
if ((Test-Path $sdkIncludeRoot) -and (Test-Path $sdkLibRoot)) {
    $sdkVer = Get-ChildItem $sdkIncludeRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if ($sdkVer) {
        $inc = @()
        foreach ($part in 'um', 'shared', 'ucrt', 'winrt', 'cppwinrt') {
            $p = Join-Path $sdkVer.FullName $part
            if (Test-Path $p) { $inc += $p }
        }
        $lib = @(
            (Join-Path $sdkLibRoot 'um\x64'),
            (Join-Path $sdkLibRoot 'ucrt\x64')
        ) | Where-Object { Test-Path $_ }
        $rcBin = Join-Path $WinsdkRoot "sdk\c\bin\$($sdkVer.Name)\x64"
        $env:PATH = $rcBin + ';' + $env:PATH
        $env:FITBOX_RC_PATH = Join-Path $rcBin 'rc.exe'
        $env:INCLUDE = ($inc -join ';') + ';' + $env:INCLUDE
        $env:LIB = ($lib -join ';') + ';' + $env:LIB
        # gpui-pre-d3d11 compiles its shaders with fxc.exe and only looks for it
        # in a registry-installed SDK, so point it at the unpacked one.
        $fxc = Join-Path $WinsdkRoot "sdk\c\bin\$($sdkVer.Name)\x64\fxc.exe"
        if (Test-Path $fxc) { $env:GPUI_FXC_PATH = $fxc }
        $env:WindowsSdkDir = $sdkIncludeRoot + '\'
        $env:WindowsSDKVersion = $sdkVer.Name + '\'
        $env:UCRTVersion = $sdkVer.Name
        Write-Host "Windows SDK $($sdkVer.Name) loaded from $WinsdkRoot"
    }
} else {
    Write-Warning "Windows SDK not found under $WinsdkRoot; kernel32.lib may be missing."
}
