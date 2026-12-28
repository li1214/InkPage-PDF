# Run only in a disposable Windows test session. Never uninstall an existing copy.
$ErrorActionPreference = "Stop"
if ($env:RUNNER_OS -ne "Windows" -or $env:GITHUB_ACTIONS -ne "true") {
  throw "Use the temporary Windows runner for the installation test."
}
$installer = @(Get-ChildItem release\InkPage-PDF-*-win-x64-setup.exe)
if ($installer.Count -ne 1) { throw "Expected one installer" }
$root = Join-Path $env:RUNNER_TEMP ("inkpage-" + [guid]::NewGuid().ToString("N"))
$exe = Join-Path $root "InkPage PDF.exe"
$uninstaller = Join-Path $root "Uninstall InkPage PDF.exe"
$registered = Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue | Get-ItemProperty | Where-Object { $_.DisplayName -like "InkPage PDF*" }
if ($registered -or (Test-Path $root)) { throw "A previous installation exists" }
$process = Start-Process -FilePath $installer[0].FullName -ArgumentList "/S /D=$root" -Wait -PassThru
if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $exe)) { throw "Installation failed at $root" }
try {
  if (!(Test-Path -LiteralPath $uninstaller)) { throw "Missing uninstaller" }
  if (!(Test-Path "HKCU:\Software\Classes\.inkpage")) { throw "Project extension was not registered" }
  $version = (Get-Item -LiteralPath $exe).VersionInfo
  if ($version.ProductName -ne "InkPage PDF") { throw "Unexpected product name" }
  $env:INKPAGE_EXECUTABLE = $exe
  $env:INKPAGE_RESULTS = "test-results/installed"
  npm run test:packaged:win
  if ($LASTEXITCODE -ne 0) { throw "Installed EXE test failed" }
  node tests/independent.mjs
  if ($LASTEXITCODE -ne 0) { throw "Installed EXE interop failed" }
  python scripts/interop.py check
  if ($LASTEXITCODE -ne 0) { throw "Independent PDF verification failed" }
} finally {
  if (Test-Path -LiteralPath $uninstaller) {
    $result = Start-Process -FilePath $uninstaller -ArgumentList "/S" -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Uninstaller failed" }
    for ($i = 0; $i -lt 30 -and (Test-Path $exe); $i++) { Start-Sleep -Milliseconds 500 }
    if (Test-Path $exe) { throw "Executable still present after uninstall" }
    Write-Output "PASS  Windows per-user install, association and uninstall"
  }
}
