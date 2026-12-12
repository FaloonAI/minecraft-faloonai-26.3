<#
.SYNOPSIS
  Автоматическая установка Freesm Launcher и сборки FaloonAI Vanilla+ 26.3 (.mrpack).
.EXAMPLE
  .\install-client.ps1
  .\install-client.ps1 -PackUrl "https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
  $source = Invoke-RestMethod 'https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1'
  & ([scriptblock]::Create($source.TrimStart([char]0xFEFF)))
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

if ($MinMemMB -le 0 -or $MaxMemMB -lt $MinMemMB) {
  throw "Требуется 0 < MinMemMB <= MaxMemMB."
}
if ($PackUrl -and $PackPath) {
  throw "Укажите только один источник: PackUrl или PackPath."
}

function Assert-WindowsPathPart([string]$Part) {
  if (-not $Part -or $Part.IndexOfAny([IO.Path]::GetInvalidFileNameChars()) -ge 0 -or
      $Part -match '[. ]$|^(?i:CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³])(?:\.|$)') {
    throw "Недопустимый компонент пути: '$Part'."
  }
}

function Assert-RelativePath([string]$Path) {
  foreach ($part in ($Path -split '[/\\]')) { Assert-WindowsPathPart $part }
}

function Test-HttpsUrl([string]$Url) {
  $uri = $null
  return [uri]::TryCreate($Url, [UriKind]::Absolute, [ref]$uri) -and
    $uri.Scheme -eq 'https' -and -not $uri.UserInfo
}

function Find-FreesmLauncher {
  $candidates = @(
    "$env:LOCALAPPDATA\Programs\FreesmLauncher\FreesmLauncher.exe",
    "$env:ProgramFiles\FreesmLauncher\FreesmLauncher.exe",
    "${env:ProgramFiles(x86)}\FreesmLauncher\FreesmLauncher.exe"
  )
  foreach ($candidate in $candidates) {
    if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
  }
  $command = Get-Command FreesmLauncher.exe -CommandType Application -ErrorAction SilentlyContinue
  if ($command) { return $command.Source }
}

function Save-WebFile([string]$Url, [string]$Destination) {
  Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination -TimeoutSec 120
}

Assert-WindowsPathPart $InstanceName
$defaultPackUrl = "https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
if (-not $PackUrl -and -not $PackPath -and $PSScriptRoot) {
  $localCandidate = Join-Path (Split-Path $PSScriptRoot -Parent) "dist\FaloonAI-VanillaPlus-26.3.mrpack"
  if (Test-Path -LiteralPath $localCandidate -PathType Leaf) { $PackPath = $localCandidate }
}
if ($PackPath) {
  $packItem = Get-Item -LiteralPath $PackPath
  if ($packItem -isnot [IO.FileInfo]) { throw "PackPath должен указывать на файл .mrpack." }
  $mrpackFile = $packItem.FullName
} else {
  if (-not $PackUrl) { $PackUrl = $defaultPackUrl }
  if (-not (Test-HttpsUrl $PackUrl)) { throw "PackUrl должен быть HTTPS-адресом." }
}

$tempRoot = Join-Path $env:TEMP ("faloonai_install_" + [guid]::NewGuid().ToString("N"))
$stageDir = $null
New-Item -ItemType Directory -Path $tempRoot | Out-Null
try {
  Write-Host "[1/5] Проверка модпака (.mrpack)..." -ForegroundColor Cyan
  if (-not $PackPath) {
    $mrpackFile = Join-Path $tempRoot "pack.mrpack"
    Save-WebFile $PackUrl $mrpackFile
  }
  $extractDir = Join-Path $tempRoot "unpacked"
  $archive = [IO.Compression.ZipFile]::OpenRead($mrpackFile)
  try {
    foreach ($entry in $archive.Entries) {
      Assert-RelativePath ($entry.FullName -replace '[/\\]$', '')
    }
  } finally {
    $archive.Dispose()
  }
  [IO.Compression.ZipFile]::ExtractToDirectory($mrpackFile, $extractDir)

  $indexPath = Join-Path $extractDir "modrinth.index.json"
  if (-not (Test-Path -LiteralPath $indexPath -PathType Leaf)) {
    throw "Внутри .mrpack отсутствует modrinth.index.json."
  }
  $index = Get-Content -LiteralPath $indexPath -Encoding UTF8 -Raw | ConvertFrom-Json
  $mcVersion = $index.dependencies.minecraft
  $fabricVersion = $index.dependencies.'fabric-loader'
  if ($index.game -ne 'minecraft' -or $index.formatVersion -ne 1 -or $index.files -isnot [array] -or
      -not $mcVersion -or -not $fabricVersion -or
      $index.dependencies.forge -or $index.dependencies.neoforge -or $index.dependencies.'quilt-loader') {
    throw "Требуется modrinth.index.json формата 1 для Minecraft с Fabric Loader и массивом files."
  }

  $paths = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
  $files = @(
    foreach ($file in $index.files) {
      if ($file.env.client -eq 'unsupported') { continue }
      Assert-RelativePath $file.path
      if (-not $paths.Add(($file.path -replace '/', '\'))) {
        throw "Повторяющийся путь в индексе: $($file.path)."
      }
      if ($file.hashes.sha512 -notmatch '^[0-9a-f]{128}$' -or -not $file.downloads) {
        throw "В индексе отсутствует SHA-512 или ссылка для $($file.path)."
      }
      foreach ($url in $file.downloads) {
        if (-not (Test-HttpsUrl $url)) { throw "Для $($file.path) требуется HTTPS-ссылка." }
      }
      $file
    }
  )

  if ($DryRun) {
    Write-Host "[DryRun] Архив и индекс проверены: $($index.name) v$($index.versionId), файлов для клиента: $($files.Count), MC=$mcVersion, Fabric=$fabricVersion." -ForegroundColor Yellow
    return
  }

  Write-Host "[2/5] Проверка Freesm Launcher..." -ForegroundColor Cyan
  $launcherExe = Find-FreesmLauncher
  if (-not $launcherExe) {
    Write-Host "Freesm Launcher не найден. Поиск установщика на GitHub..." -ForegroundColor Yellow
    $release = Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Uri "https://api.github.com/repos/FreesmTeam/FreesmLauncher/releases/latest" -Headers @{ "User-Agent" = "FaloonAI-Installer" }
    $architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    $assetPattern = switch ($architecture) {
      'X64' { '^FreesmLauncher-Windows-MSVC-Setup-.+\.exe$' }
      'Arm64' { '^FreesmLauncher-Windows-MSVC-arm64-Setup-.+\.exe$' }
      default { throw "Установка Freesm Launcher для архитектуры $architecture не поддерживается." }
    }
    $asset = $release.assets | Where-Object { $_.name -match $assetPattern } | Select-Object -First 1
    if (-not $asset) { throw "В релизе Freesm Launcher нет установщика для $architecture." }
    $installerPath = Join-Path $tempRoot "freesm-setup.exe"
    Save-WebFile $asset.browser_download_url $installerPath
    if ($asset.digest -match '^sha256:([a-f0-9]{64})$') {
      $expectedDigest = $Matches[1]
      if ((Get-FileHash -LiteralPath $installerPath -Algorithm SHA256).Hash -ne $expectedDigest) {
        throw "Контрольная сумма установщика Freesm Launcher не совпала."
      }
    }
    Write-Host "Завершите мастер установки Freesm Launcher." -ForegroundColor Yellow
    $setup = Start-Process -FilePath $installerPath -Wait -PassThru
    if ($setup.ExitCode -ne 0) { throw "Установщик Freesm Launcher завершился с кодом $($setup.ExitCode)." }
    $launcherExe = Find-FreesmLauncher
    if (-not $launcherExe) { throw "После установки FreesmLauncher.exe не найден. Проверьте путь установки." }
  }
  Write-Host "Найден: $launcherExe" -ForegroundColor Green

  $launcherRoot = Join-Path $env:APPDATA "FreesmLauncher"
  $instancesRoot = Join-Path $launcherRoot "instances"
  $instDir = Join-Path $instancesRoot $InstanceName
  $installId = [guid]::NewGuid().ToString("N")
  $stageDir = Join-Path $launcherRoot ".faloonai-staging-$installId"
  $mcDir = Join-Path $stageDir "minecraft"
  New-Item -ItemType Directory -Path $mcDir -Force | Out-Null

  Write-Host "[3/5] Скачивание файлов ($($files.Count) шт.) с проверкой SHA-512..." -ForegroundColor Cyan
  $i = 0
  foreach ($file in $files) {
    $i++
    $relPath = $file.path -replace '/', '\'
    $destPath = Join-Path $mcDir $relPath
    New-Item -ItemType Directory -Path (Split-Path $destPath -Parent) -Force | Out-Null
    Write-Progress -Activity "Скачивание модпака" -Status "[$i/$($files.Count)] $relPath" -PercentComplete ([int](100 * $i / $files.Count))
    $verified = $false
    foreach ($url in $file.downloads) {
      try {
        Save-WebFile $url $destPath
        if ((Get-FileHash -LiteralPath $destPath -Algorithm SHA512).Hash -ne $file.hashes.sha512) {
          throw "Контрольная сумма SHA-512 не совпала."
        }
        $verified = $true
        break
      } catch {
        Write-Warning "Ошибка загрузки $relPath с ${url}: $($_.Exception.Message)"
      }
    }
    if (-not $verified) { throw "Не удалось получить проверенный файл: $relPath." }
  }

  Write-Host "[4/5] Копирование файлов сборки..." -ForegroundColor Cyan
  foreach ($overrides in @("overrides", "client-overrides")) {
    $overridesDir = Join-Path $extractDir $overrides
    if (Test-Path -LiteralPath $overridesDir -PathType Container) {
      Get-ChildItem -LiteralPath $overridesDir -Force | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $mcDir -Recurse -Force
      }
    }
  }

  Write-Host "[5/5] Создание экземпляра Freesm Launcher..." -ForegroundColor Cyan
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
  [System.IO.File]::WriteAllText((Join-Path $stageDir "mmc-pack.json"), ($mmcPack | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding($false)))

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
  [System.IO.File]::WriteAllText((Join-Path $stageDir "instance.cfg"), $instanceCfg, (New-Object System.Text.UTF8Encoding($false)))

  New-Item -ItemType Directory -Path $instancesRoot -Force | Out-Null
  $backupDir = $null
  if (Test-Path -LiteralPath $instDir -PathType Container) {
    $stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $backupDir = Join-Path $launcherRoot "${InstanceName}_backup_${stamp}_${installId}"
    [IO.Directory]::Move($instDir, $backupDir)
    Write-Host "Резервная копия: $backupDir" -ForegroundColor Yellow
  }
  try {
    [IO.Directory]::Move($stageDir, $instDir)
  } catch {
    if ($backupDir -and -not (Test-Path -LiteralPath $instDir)) {
      [IO.Directory]::Move($backupDir, $instDir)
    }
    throw
  }

  Write-Host "Готово! Экземпляр '$InstanceName' установлен в: $instDir" -ForegroundColor Green
  if ($Launch) {
    Start-Process -FilePath $launcherExe -ArgumentList ('--launch "{0}"' -f $InstanceName)
  }
} finally {
  Write-Progress -Activity "Скачивание модпака" -Completed
  foreach ($directory in @($stageDir, $tempRoot)) {
    if ($directory -and (Test-Path -LiteralPath $directory -PathType Container)) {
      Remove-Item -LiteralPath $directory -Recurse -Force -ErrorAction Continue
    }
  }
}
