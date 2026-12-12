param(
    [Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)]
    [string[]] $Files
)

$ErrorActionPreference = "Stop"

$certificateBase64 = $env:WINDOWS_CERTIFICATE
$certificatePassword = $env:WINDOWS_CERTIFICATE_PASSWORD

if ([string]::IsNullOrWhiteSpace($certificateBase64)) {
    Write-Warning "WINDOWS_CERTIFICATE is not configured; Windows artifacts will be unsigned."
    exit 0
}

if ([string]::IsNullOrWhiteSpace($certificatePassword)) {
    throw "WINDOWS_CERTIFICATE_PASSWORD must be configured with WINDOWS_CERTIFICATE."
}

$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending |
    Select-Object -First 1
if (-not $signtool) {
    $command = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($command) {
        $signtool = Get-Item $command.Source
    }
}
if (-not $signtool) {
    throw "signtool.exe was not found. Ensure the Windows SDK is installed."
}

$pfxPath = Join-Path $env:RUNNER_TEMP "fitbox-codesign.pfx"
$normalized = $certificateBase64 -replace "\s", ""
[IO.File]::WriteAllBytes($pfxPath, [Convert]::FromBase64String($normalized))

try {
    foreach ($file in $Files) {
        if (-not (Test-Path $file)) {
            throw "Signing target does not exist: $file"
        }
        Write-Host "Signing $file"
        & $signtool.FullName sign `
            /f $pfxPath `
            /p $certificatePassword `
            /fd SHA256 `
            /tr "http://timestamp.digicert.com" `
            /td SHA256 `
            $file
        if ($LASTEXITCODE -ne 0) {
            throw "signtool failed for $file with exit code $LASTEXITCODE"
        }
        & $signtool.FullName verify /pa /v $file
        if ($LASTEXITCODE -ne 0) {
            throw "Signature verification failed for $file"
        }
    }
} finally {
    Remove-Item -LiteralPath $pfxPath -Force -ErrorAction SilentlyContinue
}