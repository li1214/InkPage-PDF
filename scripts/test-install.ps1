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
$pdfEntry = Get-Item "HKCU:\Software\Classes\.pdf" -ErrorAction SilentlyContinue
$oldPdf = if ($pdfEntry) { $pdfEntry.GetValue("") } else { $null }
$process = Start-Process -FilePath $installer[0].FullName -ArgumentList "/S /D=$root" -Wait -PassThru
if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $exe)) { throw "Installation failed at $root" }
try {
  if (!(Test-Path -LiteralPath $uninstaller)) { throw "Missing uninstaller" }
  if (!(Test-Path "HKCU:\Software\Classes\.inkpage")) { throw "Project extension was not registered" }
  $version = (Get-Item -LiteralPath $exe).VersionInfo
  if ($version.ProductName -ne "InkPage PDF") { throw "Unexpected product name" }
  $command = (Get-Item "HKCU:\Software\Classes\InkPage.PDF.Project\shell\open\command").GetValue("")
  if ($command -ne ('"' + $exe + '" "%1"')) { throw "Incorrect file association" }
  if (Get-Item "HKCU:\Software\Classes\.pdf" -ErrorAction SilentlyContinue) {
    if ((Get-Item "HKCU:\Software\Classes\.pdf").GetValue("") -ne $oldPdf) { throw "Overrode PDF reader" }
  } elseif ($null -ne $oldPdf) { throw "Removed PDF reader" }
  python scripts/test_windows.py "$exe"
  if ($LASTEXITCODE -ne 0) { throw "Installed release failed" }
  $document = Join-Path $root 'keep my file.pdf'
  Copy-Item "assets\sample.pdf" $document
} finally {
  if (Test-Path -LiteralPath $uninstaller) {
    $result = Start-Process -FilePath $uninstaller -ArgumentList "/S" -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Uninstaller failed" }
    for ($i = 0; $i -lt 30 -and (Test-Path $exe); $i++) { Start-Sleep -Milliseconds 500 }
    if (Test-Path $exe) { throw "Executable still present after uninstall" }
    if (Test-Path "HKCU:\Software\Classes\InkPage.PDF.Project") { throw "Orphan association" }
    if ($document -and !(Test-Path -LiteralPath $document)) { throw "Removed a user document" }
    Write-Output "PASS  Windows per-user install, association and uninstall"
  }
}
