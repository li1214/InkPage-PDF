# Run only in a disposable Windows test session. Never uninstall an existing copy.
param([switch]$Upgrade)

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
$product = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\42bcac92-8f26-5ad0-bbe0-18c68280f7d9"
$document = Join-Path $root 'keep my file.pdf'
$nested = Join-Path $root 'resources\保留 文件.inkpage'
if ($Upgrade) {
  # Use the actual previous public installer only inside a fresh hosted runner.
  if ($env:RUNNER_ENVIRONMENT -ne "github-hosted") { throw "Use a hosted runner for upgrade testing" }
  $download = Join-Path $env:RUNNER_TEMP ("legacy-" + [guid]::NewGuid().ToString("N") + ".exe")
  $url = "https://github.com/li1214/InkPage-PDF/releases/download/v0.1.3/InkPage-PDF-0.1.3-win-x64-setup.exe"
  curl.exe --fail --location --silent --show-error --proto '=https' --proto-redir '=https' --retry 3 --max-time 180 --output "$download" "$url"
  if ($LASTEXITCODE -ne 0) { throw "Unable to obtain the previous release" }
  if ((Get-FileHash -Algorithm SHA256 -LiteralPath $download).Hash -ne "8082fda0147f9fd44e0b80ad4691b024d41ed3b5bae248f90a86d503946e0216") {
    throw "Previous installer failed the SHA-256 check"
  }
  $prior = Start-Process -FilePath $download -ArgumentList "/S /D=$root" -Wait -PassThru
  if ($prior.ExitCode -ne 0 -or !(Test-Path -LiteralPath "$root\resources\app.asar")) {
    throw "Expected a clean 0.1.3 installation"
  }
  if ((Get-ItemProperty $product).DisplayVersion -ne "0.1.3") { throw "Unexpected previous version" }
  Copy-Item "assets\sample.pdf" $document
  $savedProject = Get-Item "test-results\desktop\editor-*\报价修订.inkpage"
  Copy-Item -LiteralPath $savedProject.FullName -Destination $nested
  $pdfHash = (Get-FileHash -LiteralPath $document).Hash
  $projectHash = (Get-FileHash -LiteralPath $nested).Hash
  Write-Output "PASS  Previous public installer verified and 0.1.3 installed"
}
$preserve = $Upgrade.IsPresent
$arguments = if ($Upgrade) { "/S" } else { "/S /D=$root" }
$process = Start-Process -FilePath $installer[0].FullName -ArgumentList $arguments -Wait -PassThru
if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $exe)) { throw "Installation failed at $root" }
try {
  if (!(Test-Path -LiteralPath $uninstaller)) { throw "Missing uninstaller" }
  if (!(Test-Path "HKCU:\Software\Classes\.inkpage")) { throw "Project extension was not registered" }
  $version = (Get-Item -LiteralPath $exe).VersionInfo
  if ($version.ProductName -ne "InkPage PDF") { throw "Unexpected product name" }
  $command = (Get-Item "HKCU:\Software\Classes\InkPage Project\shell\open\command").GetValue("")
  if ($command -ne ('"' + $exe + '" "%1"')) { throw "Incorrect file association" }
  if (Get-Item "HKCU:\Software\Classes\.pdf" -ErrorAction SilentlyContinue) {
    if ((Get-Item "HKCU:\Software\Classes\.pdf").GetValue("") -ne $oldPdf) { throw "Overrode PDF reader" }
  } elseif ($null -ne $oldPdf) { throw "Removed PDF reader" }
  $info = Get-ItemProperty $product
  if ($info.InstallLocation -ne $root -or $installer[0].Name -ne ("InkPage-PDF-" + $info.DisplayVersion + "-win-x64-setup.exe")) {
    throw "Version or install path mismatch"
  }
  $bytes = (Get-ChildItem "release\win-x64" -Recurse -File | Measure-Object -Property Length -Sum).Sum
  if ($info.EstimatedSize -ne [math]::Ceiling($bytes / 1024.0)) { throw "Incorrect installed size" }
  if ((Get-Item "HKCU:\Software\Classes\.inkpage").GetValue("") -ne "InkPage Project") { throw "Changed project class" }
  if ($Upgrade) {
    if ((Get-FileHash -LiteralPath $document).Hash -ne $pdfHash -or (Get-FileHash -LiteralPath $nested).Hash -ne $projectHash) {
      throw "User files changed during upgrade"
    }
    foreach ($name in Get-Content 'scripts\windows-legacy-files.txt') {
      if (Test-Path -LiteralPath (Join-Path $root $name)) { throw "Orphan Electron file $name" }
    }
    # The package inventory must match byte-for-byte apart from our own fixtures.
    $env:INKPAGE_UPGRADE_FIXTURES = "1"
    Write-Output "PASS  In-place 0.1.3 upgrade, preserved PDF and project, retired runtime and size"
  }
  python scripts/test_windows.py "$exe"
  if ($LASTEXITCODE -ne 0) { throw "Installed release failed" }
  if (!$Upgrade) {
    Copy-Item "assets\sample.pdf" $document
    $preserve = $true
  }
} finally {
  if (Test-Path -LiteralPath $uninstaller) {
    $result = Start-Process -FilePath $uninstaller -ArgumentList "/S" -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Uninstaller failed" }
    for ($i = 0; $i -lt 30 -and (Test-Path $exe); $i++) { Start-Sleep -Milliseconds 500 }
    if (Test-Path $exe) { throw "Executable still present after uninstall" }
    if (Test-Path "HKCU:\Software\Classes\InkPage Project") { throw "Orphan association" }
    if ($preserve -and !(Test-Path -LiteralPath $document)) { throw "Removed a user document" }
    if ($Upgrade) {
      if ((Get-FileHash -LiteralPath $nested).Hash -ne $projectHash -or (Get-FileHash -LiteralPath $document).Hash -ne $pdfHash) {
        throw "User files changed during uninstall"
      }
    }
    if (Test-Path $product) { throw "Orphan uninstall registration" }
    Write-Output "PASS  Windows per-user install, association and uninstall"
  }
}
