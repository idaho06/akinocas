# Builds the signed Windows installer: the app, the setup program and its uninstaller carry an
# Authenticode signature. Run by `just package-signed`.
#
# The private key stays with the certificate provider (with Certum, in the SimplySign cloud), and
# the certificate appears in the Windows user store while SimplySign Desktop is connected. The
# certificate is picked by its SHA-1 thumbprint, read from ACAS_SIGN_THUMBPRINT. SIGNTOOL
# overrides the search for signtool.exe in the Windows SDK.

param(
    [switch]$CheckOnly,
    [string]$Version,
    [string]$Iscc
)

$ErrorActionPreference = 'Stop'

$thumbprint = "$env:ACAS_SIGN_THUMBPRINT" -replace '[^0-9A-Fa-f]', ''
if ($thumbprint.Length -ne 40) {
    throw 'Set ACAS_SIGN_THUMBPRINT to the 40-digit SHA-1 thumbprint of the code signing certificate.'
}
if (-not (Test-Path "Cert:\CurrentUser\My\$thumbprint")) {
    throw "No certificate $thumbprint in the user store. Is SimplySign Desktop connected?"
}

$signtool = $env:SIGNTOOL
if (-not $signtool) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } |
        Select-Object -Last 1 -ExpandProperty FullName
}
if (-not $signtool) {
    throw 'signtool.exe not found: install the Windows SDK or set SIGNTOOL.'
}

if ($CheckOnly) { return }

$src = (Resolve-Path "$PSScriptRoot\..\..").Path

# Inno Setup expands $q to a quote and $f to the quoted file to sign.
$signCommand = '/Ssign=$q' + $signtool + '$q sign /sha1 ' + $thumbprint +
    ' /fd sha256 /tr http://time.certum.pl /td sha256 /d AkinoCAS $f'

& $Iscc /Q /DSign $signCommand "/DAppVersion=$Version" "/DSrc=$src" "$src\packaging\windows\akinocas.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE." }

$app = "$src\target\release\acas-app.exe"
& $signtool verify /pa $app "$src\target\package\akinocas-$Version-setup.exe"
if ($LASTEXITCODE -ne 0) { throw 'Signature verification failed.' }

# The signed app under the name the MCP bundle takes.
Copy-Item $app "$src\target\package\akinocas.exe" -Force
