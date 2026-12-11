<#
.SYNOPSIS
  Автоматическая установка Freesm Launcher и сборки FaloonAI Vanilla+ 26.3 (.mrpack).
.EXAMPLE
  .\install-client.ps1
  .\install-client.ps1 -PackUrl "https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
  irm https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1 | iex
#>
param(
  [string]$PackUrl = "",
  [string]$PackPath = "",
  [string]$InstanceName = "FaloonAI 26.3",
  [int]$MinMemMB = 4096,
  [int]$MaxMemMB = 6144,
  [switch]$DryRun,
  [switch]$Launch
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$DefaultPackUrl = "https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
if (-not $PackPath -and $PSScriptRoot) {
  $localCandidate = Join-Path (Split-Path $PSScriptRoot -Parent) "dist\FaloonAI-VanillaPlus-26.3.mrpack"
  if (Test-Path $localCandidate) { $PackPath = $localCandidate }
}

function Find-FreesmLauncher {
  $candidates = @(
    "$env:LOCALAPPDATA\Programs\FreesmLauncher\FreesmLauncher.exe",
    "$env:ProgramFiles\FreesmLauncher\FreesmLauncher.exe",
    "${env:ProgramFiles(x86)}\FreesmLauncher\FreesmLauncher.exe"
  )
  foreach ($c in $candidates) {
    if (Test-Path $c) { return $c }
  }
  $cmd = Get-Command FreesmLauncher.exe -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  return $null
}

Write-Host "[1/5] Проверка Freesm Launcher..." -ForegroundColor Cyan
$launcherExe = Find-FreesmLauncher
if (-not $launcherExe) {
  Write-Host "Freesm Launcher не найден. Поиск актуального релиза на GitHub..." -ForegroundColor Yellow
  $release = Invoke-RestMethod -Uri "https://api.github.com/repos/FreesmTeam/FreesmLauncher/releases/latest" -Headers @{ "User-Agent" = "FaloonAI-Installer" }
  $asset = $release.assets | Where-Object { $_.name -match 'Windows.*Setup.*\.exe$' -or $_.name -match 'Windows.*\.exe$' } | Select-Object -First 1
  if (-not $asset) {
    throw "Не удалось найти Windows-установщик в последнем релизе FreesmLauncher."
  }
  $installerPath = Join-Path $env:TEMP $asset.name
  Write-Host "Скачивание $($asset.name)..."
  if (-not $DryRun) {
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $installerPath
    Write-Host "Запуск установщика Freesm Launcher (завершите мастер установки)..." -ForegroundColor Yellow
    Start-Process -FilePath $installerPath -Wait
    $launcherExe = Find-FreesmLauncher
  }
} else {
  Write-Host "Найден: $launcherExe" -ForegroundColor Green
}

Write-Host "[2/5] Подготовка модпака (.mrpack)..." -ForegroundColor Cyan
$tempRoot = Join-Path $env:TEMP ("faloonai_install_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null

try {
  $mrpackFile = $PackPath
  $effectiveUrl = if ($PackUrl) { $PackUrl } elseif (-not $mrpackFile -or -not (Test-Path $mrpackFile)) { $DefaultPackUrl } else { "" }

  if ($effectiveUrl) {
    $mrpackFile = Join-Path $tempRoot "pack.mrpack"
    Write-Host "Скачивание модпака с $effectiveUrl..."
    Invoke-WebRequest -Uri $effectiveUrl -OutFile $mrpackFile
  } else {
    Write-Host "Используется локальный модпак: $mrpackFile" -ForegroundColor Green
  }

  $extractDir = Join-Path $tempRoot "unpacked"
  [System.IO.Compression.ZipFile]::ExtractToDirectory($mrpackFile, $extractDir)

  $indexPath = Join-Path $extractDir "modrinth.index.json"
  if (-not (Test-Path $indexPath)) {
    throw "Внутри .mrpack отсутствует modrinth.index.json"
  }
  $index = Get-Content $indexPath -Raw | ConvertFrom-Json
  $mcVersion = $index.dependencies.minecraft
  $fabricVersion = $index.dependencies.'fabric-loader'
  if (-not $mcVersion) { $mcVersion = "26.3" }
  if (-not $fabricVersion) { $fabricVersion = "0.20.1" }

  if ($DryRun) {
    Write-Host "[DryRun] Модпак валиден: $($index.name) v$($index.versionId), модов: $($index.files.Count), MC=$mcVersion, Fabric=$fabricVersion" -ForegroundColor Yellow
    return
  }

  $instancesRoot = Join-Path $env:APPDATA "FreesmLauncher\instances"
  $instDir = Join-Path $instancesRoot $InstanceName
  $mcDir = Join-Path $instDir "minecraft"

  if (Test-Path $instDir) {
    $stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $bak = "${instDir}_backup_${stamp}"
    Write-Host "Существующий экземпляр найден; резервная копия -> $bak" -ForegroundColor Yellow
    Move-Item -Path $instDir -Destination $bak -Force
  }

  New-Item -ItemType Directory -Path "$mcDir\mods" -Force | Out-Null

  Write-Host "[3/5] Скачивание модов ($($index.files.Count) шт.) с проверкой SHA-512..." -ForegroundColor Cyan
  $i = 0
  $total = $index.files.Count
  foreach ($f in $index.files) {
    $i++
    $relPath = $f.path -replace '/', '\'
    $destPath = Join-Path $mcDir $relPath
    $destParent = Split-Path $destPath -Parent
    if (-not (Test-Path $destParent)) { New-Item -ItemType Directory -Path $destParent -Force | Out-Null }

    $url = $f.downloads[0]
    Write-Progress -Activity "Скачивание модов" -Status "[$i/$total] $relPath" -PercentComplete ([int](($i / $total) * 100))
    Invoke-WebRequest -Uri $url -OutFile $destPath

    if ($f.hashes.sha512) {
      $actual = (Get-FileHash -Path $destPath -Algorithm SHA512).Hash.ToLower()
      if ($actual -ne $f.hashes.sha512.ToLower()) {
        Remove-Item $destPath -Force
        throw "Ошибка контрольной суммы SHA-512 для $relPath"
      }
    }
  }
  Write-Progress -Activity "Скачивание модов" -Completed

  Write-Host "[4/5] Копирование конфигураций, ресурс-паков и шейдерпаков..." -ForegroundColor Cyan
  $overridesDir = Join-Path $extractDir "overrides"
  if (Test-Path $overridesDir) {
    Copy-Item "$overridesDir\*" -Destination $mcDir -Recurse -Force
  }

  Write-Host "[5/5] Создание конфигурации экземпляра Freesm Launcher (Java 25 + ZGC)..." -ForegroundColor Cyan
  $mmcPack = [ordered]@{
    components = @(
      [ordered]@{
        cachedConflicts = @(@{ uid = "org.lwjgl" })
        cachedName = "LWJGL 3"
        cachedVersion = "3.4.3"
        cachedVolatile = $true
        dependencyOnly = $true
        uid = "org.lwjgl3"
        version = "3.4.3"
      },
      [ordered]@{
        cachedName = "Minecraft"
        cachedRequires = @(@{ suggests = "3.4.3"; uid = "org.lwjgl3" })
        cachedVersion = $mcVersion
        important = $true
        uid = "net.minecraft"
        version = $mcVersion
      },
      [ordered]@{
        cachedName = "Intermediary Mappings"
        cachedRequires = @(@{ equals = $mcVersion; uid = "net.minecraft" })
        cachedVersion = $mcVersion
        cachedVolatile = $true
        dependencyOnly = $true
        uid = "net.fabricmc.intermediary"
        version = $mcVersion
      },
      [ordered]@{
        cachedName = "Fabric Loader"
        cachedRequires = @(@{ uid = "net.fabricmc.intermediary" })
        cachedVersion = $fabricVersion
        uid = "net.fabricmc.fabric-loader"
        version = $fabricVersion
      }
    )
    formatVersion = 1
  }
  [System.IO.File]::WriteAllText((Join-Path $instDir "mmc-pack.json"), ($mmcPack | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding($false)))

  $instanceCfg = @"
[General]
ConfigVersion=1.3
InstanceType=OneSix
OverrideMemory=true
MinMemAlloc=$MinMemMB
MaxMemAlloc=$MaxMemMB
OverrideJavaArgs=true
JvmArgs=-XX:+UseZGC -XX:+AlwaysPreTouch
name=$InstanceName
"@
  [System.IO.File]::WriteAllText((Join-Path $instDir "instance.cfg"), $instanceCfg, (New-Object System.Text.UTF8Encoding($false)))

  Write-Host "Готово! Экземпляр '$InstanceName' установлен в: $instDir" -ForegroundColor Green
  if ($Launch -and $launcherExe) {
    Start-Process -FilePath $launcherExe -ArgumentList "--launch", $InstanceName
  }
} finally {
  if (Test-Path $tempRoot) { Remove-Item $tempRoot -Recurse -Force }
}
