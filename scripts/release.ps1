<#
.SYNOPSIS
  Сборка .mrpack, проверка и публикация релиза по тегу v<PackVersion>.
.EXAMPLE
  .\scripts\release.ps1
  .\scripts\release.ps1 -PackVersion 1.1.0
#>
param(
  [string]$PackVersion = "",
  [string]$InstancePath = "$env:APPDATA\FreesmLauncher\instances\26.3 Fabric\minecraft",
  [switch]$SkipTests,
  [switch]$NoPush
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path $PSScriptRoot -Parent
$packConfigPath = Join-Path $repoRoot 'pack.json'
if (-not $PSBoundParameters.ContainsKey('InstancePath') -and (Test-Path -LiteralPath $packConfigPath -PathType Leaf)) {
  $packConfig = Get-Content -LiteralPath $packConfigPath -Encoding UTF8 -Raw | ConvertFrom-Json
  if ($packConfig.sourceInstancePath) {
    $InstancePath = [Environment]::ExpandEnvironmentVariables($packConfig.sourceInstancePath)
  }
}

Push-Location $repoRoot
try {
  git fetch --tags --quiet 2>$null | Out-Null
  $global:LASTEXITCODE = 0
  if (-not $PackVersion) {
    $latestTag = git tag -l "v*" --sort=-v:refname 2>$null | Select-Object -First 1
    $suggested = "1.0.0"
    if ($latestTag -match '^v(\d+)\.(\d+)\.(\d+)$') {
      $suggested = "{0}.{1}.{2}" -f $Matches[1], $Matches[2], ([int]$Matches[3] + 1)
    }
    $inputVersion = Read-Host "Версия релиза [$suggested]"
    $PackVersion = if ([string]::IsNullOrWhiteSpace($inputVersion)) { $suggested } else { $inputVersion.Trim() }
  }

  if ($PackVersion -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') {
    throw "Неверный формат версии '$PackVersion'. Ожидается SemVer, например 1.1.0."
  }

  $tag = "v$PackVersion"
  $existingTag = git tag -l $tag
  if ($existingTag) {
    throw "Тег $tag уже существует."
  }

  Write-Host "[1/4] Сборка .mrpack ($PackVersion)..." -ForegroundColor Cyan
  & (Join-Path $PSScriptRoot 'build-mrpack.ps1') -InstancePath $InstancePath -PackVersion $PackVersion

  Write-Host "[2/4] Проверка архива через -DryRun..." -ForegroundColor Cyan
  & (Join-Path $PSScriptRoot 'install-client.ps1') -DryRun

  if (-not $SkipTests) {
    Write-Host "[3/4] Запуск автотестов установщика..." -ForegroundColor Cyan
    & (Join-Path $repoRoot 'tests\install-client.Tests.ps1')
  }

  Write-Host "[4/4] Создание коммита и тега $tag..." -ForegroundColor Cyan
  git add dist/FaloonAI-VanillaPlus-26.3.mrpack
  if ($LASTEXITCODE -ne 0) { throw "git add завершился с кодом $LASTEXITCODE." }

  git diff --cached --quiet
  if ($LASTEXITCODE -eq 1) {
    git commit -m "Release $tag"
    if ($LASTEXITCODE -ne 0) { throw "git commit завершился с кодом $LASTEXITCODE." }
  } elseif ($LASTEXITCODE -ne 0) {
    throw "git diff --cached завершился с кодом $LASTEXITCODE."
  }

  git tag $tag
  if ($LASTEXITCODE -ne 0) { throw "git tag завершился с кодом $LASTEXITCODE." }

  if (-not $NoPush) {
    git push
    if ($LASTEXITCODE -ne 0) { throw "git push завершился с кодом $LASTEXITCODE." }
    git push origin $tag
    if ($LASTEXITCODE -ne 0) { throw "git push origin $tag завершился с кодом $LASTEXITCODE." }
    Write-Host "Релиз $tag отправлен на GitHub. GitHub Actions опубликует .mrpack в Releases." -ForegroundColor Green
  } else {
    Write-Host "Тег $tag создан локально (-NoPush). Для публикации выполните: git push; git push origin $tag" -ForegroundColor Yellow
  }
} finally {
  Pop-Location
}
