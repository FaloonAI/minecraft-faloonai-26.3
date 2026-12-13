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
  [switch]$Launch,
  [switch]$PreserveOptions,
  [string]$LauncherPath = "",
  [string]$LauncherDataDir = "",
  [string]$JavaPath = "",
  [string]$LwjglVersion = "3.4.3",
  [ValidateSet('Auto', 'Low', 'Balanced', 'High')]
  [string]$HardwareProfile = "Balanced",
  [ValidateSet('G1GC', 'ZGC', 'Default')]
  [string]$GcMode = "G1GC",
  [string]$JvmArgs = "",
  [ValidateSet('Auto', 'Freesm', 'TLauncher', 'Legacy', 'Minecraft')]
  [string]$Launcher = "Auto",
  [string]$MinecraftDir = ""
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch { }
try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls13
} catch { }

if ($PSScriptRoot) {
  $packConfigPath = Join-Path (Split-Path $PSScriptRoot -Parent) 'pack.json'
  if (Test-Path -LiteralPath $packConfigPath -PathType Leaf) {
    $packConfig = Get-Content -LiteralPath $packConfigPath -Encoding UTF8 -Raw | ConvertFrom-Json
    if (-not $PSBoundParameters.ContainsKey('InstanceName') -and $packConfig.instanceName) {
      $InstanceName = $packConfig.instanceName
    }
    if (-not $PSBoundParameters.ContainsKey('LwjglVersion') -and $packConfig.lwjglVersion) {
      $LwjglVersion = $packConfig.lwjglVersion
    }
  }
}

$isInteractive = -not $DryRun -and -not $PackPath -and -not $PackUrl -and -not $env:CI -and -not [Console]::IsInputRedirected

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

function Get-AbsoluteFileSystemPath([string]$Path) {
  $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
}

function Test-FreesmAccountExists([string]$DataRoot) {
  $accPath = Join-Path $DataRoot 'accounts.json'
  if (-not (Test-Path -LiteralPath $accPath -PathType Leaf)) { return $false }
  try {
    $acc = Get-Content -LiteralPath $accPath -Encoding UTF8 -Raw | ConvertFrom-Json
    return (@($acc.accounts).Count -gt 0)
  } catch {
    return $false
  }
}

function Get-HardwareSummary {
  $ramGB = 16
  $cores = [Environment]::ProcessorCount
  $gpus = @()
  try {
    $cs = Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction Stop
    if ($cs.TotalPhysicalMemory) {
      $ramGB = [int][math]::Round($cs.TotalPhysicalMemory / 1GB)
    }
    $gpus = @(Get-CimInstance -ClassName Win32_VideoController -ErrorAction Stop | Where-Object { $_.Name } | Select-Object -ExpandProperty Name)
  } catch { }
  $discrete = @($gpus | Where-Object { $_ -match '(?i)NVIDIA|GeForce|RTX|GTX|Radeon\s+RX|Arc\s+A|Quadro' })
  $gpuDisplay = if ($discrete.Count -gt 0) { $discrete[0] } elseif ($gpus.Count -gt 0) { $gpus[0] } else { "Unknown GPU" }
  return @{
    RamGB         = $ramGB
    LogicalCores  = $cores
    GpuName       = $gpuDisplay
    IsDiscreteGpu = ($discrete.Count -gt 0)
  }
}

function Resolve-HardwareProfile([string]$Requested, [hashtable]$Hardware) {
  if ($Requested -ne 'Auto') { return $Requested }
  if ($Hardware.RamGB -lt 14 -or (-not $Hardware.IsDiscreteGpu -and $Hardware.RamGB -lt 24)) {
    return 'Low'
  }
  if ($Hardware.RamGB -ge 28 -and $Hardware.GpuName -match '(?i)(RTX\s*(30[6-9]0|40\d0|50\d0)|RX\s*(6[7-9]\d0|7[7-9]\d0|90\d0))') {
    return 'High'
  }
  return 'Balanced'
}

function Get-HardwareProfileSettings([string]$ProfileName) {
  $profiles = @{
    Low = @{
      MinMemMB           = 2048
      MaxMemMB           = 4096
      RenderDistance     = 6
      SimulationDistance = 5
      Particles          = 2
      EntityDistance     = '0.75'
      BiomeBlend         = 1
      MipmapLevels       = 2
      DhDistance         = 64
      DhQuality          = 'LOW'
      ShaderPack         = 'Mellow v3.5.1.zip'
      EnableShaders      = 'false'
    }
    Balanced = @{
      MinMemMB           = 4096
      MaxMemMB           = 6144
      RenderDistance     = 8
      SimulationDistance = 6
      Particles          = 1
      EntityDistance     = '1.0'
      BiomeBlend         = 2
      MipmapLevels       = 4
      DhDistance         = 128
      DhQuality          = 'MEDIUM'
      ShaderPack         = 'MakeUp-UltraFast-9.6b.zip'
      EnableShaders      = 'false'
    }
    High = @{
      MinMemMB           = 4096
      MaxMemMB           = 8192
      RenderDistance     = 12
      SimulationDistance = 6
      Particles          = 0
      EntityDistance     = '1.25'
      BiomeBlend         = 3
      MipmapLevels       = 4
      DhDistance         = 192
      DhQuality          = 'MEDIUM'
      ShaderPack         = 'ComplementaryReimagined_r5.10.1.zip'
      EnableShaders      = 'false'
    }
  }
  return $profiles[$ProfileName]
}

function Apply-HardwareProfileToOverrides([string]$McDir, [hashtable]$ProfileSettings, [bool]$SkipOptions) {
  $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
  $optPath = Join-Path $McDir 'options.txt'
  if (-not $SkipOptions -and (Test-Path -LiteralPath $optPath -PathType Leaf)) {
    $opt = [System.IO.File]::ReadAllText($optPath, [System.Text.Encoding]::UTF8)
    $opt = $opt -replace '(?m)^renderDistance:\d+', ("renderDistance:{0}" -f $ProfileSettings.RenderDistance)
    $opt = $opt -replace '(?m)^simulationDistance:\d+', ("simulationDistance:{0}" -f $ProfileSettings.SimulationDistance)
    $opt = $opt -replace '(?m)^particles:\d+', ("particles:{0}" -f $ProfileSettings.Particles)
    $opt = $opt -replace '(?m)^entityDistanceScaling:[0-9.]+', ("entityDistanceScaling:{0}" -f $ProfileSettings.EntityDistance)
    $opt = $opt -replace '(?m)^biomeBlendRadius:\d+', ("biomeBlendRadius:{0}" -f $ProfileSettings.BiomeBlend)
    $opt = $opt -replace '(?m)^mipmapLevels:\d+', ("mipmapLevels:{0}" -f $ProfileSettings.MipmapLevels)
    [System.IO.File]::WriteAllText($optPath, $opt, $utf8NoBom)
  }

  $dhPath = Join-Path $McDir 'config\DistantHorizons.toml'
  if (Test-Path -LiteralPath $dhPath -PathType Leaf) {
    $dh = [System.IO.File]::ReadAllText($dhPath, [System.Text.Encoding]::UTF8)
    $dh = $dh -replace '(?m)^(\s*lodChunkRenderDistanceRadius\s*=\s*)\d+', ('${1}' + $ProfileSettings.DhDistance)
    $dh = $dh -replace '(?m)^(\s*verticalQuality\s*=\s*)"[^"]+"', ('${1}"' + $ProfileSettings.DhQuality + '"')
    $dh = $dh -replace '(?m)^(\s*horizontalQuality\s*=\s*)"[^"]+"', ('${1}"' + $ProfileSettings.DhQuality + '"')
    $dh = $dh -replace '(?m)^(\s*enableSsao\s*=\s*)(true|false)', '${1}false'
    [System.IO.File]::WriteAllText($dhPath, $dh, $utf8NoBom)
  }

  $irisPath = Join-Path $McDir 'config\iris.properties'
  if (Test-Path -LiteralPath $irisPath -PathType Leaf) {
    $iris = [System.IO.File]::ReadAllText($irisPath, [System.Text.Encoding]::UTF8)
    $iris = $iris -replace '(?m)^shaderPack=.*$', ("shaderPack={0}" -f $ProfileSettings.ShaderPack)
    $iris = $iris -replace '(?m)^enableShaders=.*$', ("enableShaders={0}" -f $ProfileSettings.EnableShaders)
    [System.IO.File]::WriteAllText($irisPath, $iris, $utf8NoBom)
  }
}

function Find-FreesmLauncher {
  if ($LauncherPath) {
    $path = Get-AbsoluteFileSystemPath $LauncherPath
    if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or [IO.Path]::GetExtension($path) -ne '.exe') {
      throw "LauncherPath должен указывать на существующий файл FreesmLauncher.exe: $path"
    }
    return $path
  }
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

function Get-FreesmDataRoot([string]$Executable) {
  if ($LauncherDataDir) { return Get-AbsoluteFileSystemPath $LauncherDataDir }
  if ($env:FREESMLAUNCHER_DATA_DIR) { return Get-AbsoluteFileSystemPath $env:FREESMLAUNCHER_DATA_DIR }
  $exeDir = Split-Path -LiteralPath $Executable
  $portableData = Join-Path $exeDir 'UserData'
  if (Test-Path -LiteralPath $portableData -PathType Container) { return $portableData }
  if (Test-Path -LiteralPath (Join-Path $exeDir 'portable.txt') -PathType Leaf) { return $exeDir }
  return Join-Path $env:APPDATA 'FreesmLauncher'
}

function Read-FreesmSettings([string]$Root) {
  $settings = @{}
  $config = Join-Path $Root 'freesmlauncher.cfg'
  if (Test-Path -LiteralPath $config -PathType Leaf) {
    foreach ($line in (Get-Content -LiteralPath $config -Encoding UTF8)) {
      if ($line -match '^\s*(InstanceDir|JavaPath)\s*=\s*(.*?)\s*$') {
        $key = $Matches[1]
        $value = $Matches[2].Trim('"')
        if ($value -notmatch '^\\\\[^\\]') { $value = $value.Replace('\\', '\') }
        $settings[$key] = $value
      }
    }
  }
  return $settings
}

function Resolve-FreesmPath([string]$Root, [string]$Path) {
  if (-not [IO.Path]::IsPathRooted($Path)) { $Path = Join-Path $Root $Path }
  return Get-AbsoluteFileSystemPath $Path
}

function Resolve-InstanceJvmArgs([string]$Mode, [string]$CustomJvmArgs) {
  if (-not [string]::IsNullOrWhiteSpace($CustomJvmArgs)) {
    return @{ Override = $true; Args = $CustomJvmArgs.Trim() }
  }
  switch ($Mode) {
    'G1GC' {
      return @{
        Override = $true
        Args     = '-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M'
      }
    }
    'ZGC' {
      return @{
        Override = $true
        Args     = '-XX:+UseZGC -XX:+AlwaysPreTouch'
      }
    }
    'Default' {
      return @{ Override = $false; Args = '' }
    }
  }
}

function Test-CompatibleJava([string]$Executable) {
  $process = New-Object System.Diagnostics.Process
  try {
    $process.StartInfo.FileName = $Executable
    $process.StartInfo.Arguments = if ($GcMode -eq 'ZGC') { '-XX:+UseZGC -version' } else { '-version' }
    $process.StartInfo.UseShellExecute = $false
    $process.StartInfo.RedirectStandardOutput = $true
    $process.StartInfo.RedirectStandardError = $true
    $process.StartInfo.CreateNoWindow = $true
    [void]$process.Start()
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    if (-not $process.WaitForExit(15000)) {
      $process.Kill()
      return $false
    }
    $versionOutput = $stdout.GetAwaiter().GetResult() + "`n" + $stderr.GetAwaiter().GetResult()
    return $process.ExitCode -eq 0 -and $versionOutput -match '(?m)^\s*(?:openjdk|java) version "(\d+)(?:[.+"-])' -and [int]$Matches[1] -ge 25
  } catch {
    Write-Verbose "Ошибка проверки Java ($Executable): $($_.Exception.Message)"
    return $false
  } finally {
    $process.Dispose()
  }
}

function Find-CompatibleJava([string]$Root, [string]$ConfiguredPath) {
  $candidates = if ($JavaPath) {
    Get-AbsoluteFileSystemPath $JavaPath
  } else {
    if ($ConfiguredPath) {
      if ($ConfiguredPath -in @('java', 'java.exe', 'javaw', 'javaw.exe')) {
        Get-Command java.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
      } else {
        Resolve-FreesmPath $Root $ConfiguredPath
      }
    }
    $managedRoot = Join-Path $Root 'java'
    if (Test-Path -LiteralPath $managedRoot -PathType Container) {
      Get-ChildItem -LiteralPath $managedRoot -Directory | ForEach-Object { Join-Path $_.FullName 'bin\java.exe' }
    }
    if ($env:JAVA_HOME) { Join-Path $env:JAVA_HOME 'bin\java.exe' }
    Get-Command java.exe -All -CommandType Application -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
  }
  foreach ($candidate in ($candidates | Select-Object -Unique)) {
    if ([IO.Path]::GetFileName($candidate) -eq 'javaw.exe') {
      $candidate = Join-Path (Split-Path -LiteralPath $candidate) 'java.exe'
    }
    if ([IO.Path]::GetExtension($candidate) -eq '.exe' -and (Test-Path -LiteralPath $candidate -PathType Leaf) -and
        (Test-CompatibleJava $candidate)) {
      return $candidate
    }
  }
  if ($JavaPath) { throw "JavaPath '$JavaPath' не прошёл проверку Java 25+." }
  throw "Java 25+ не найдена. Установите Java через Freesm или укажите -JavaPath с путём к java.exe."
}

function Save-WebFile([string]$Url, [string]$Destination, [int]$MaxAttempts = 4) {
  $ProgressPreference = 'SilentlyContinue'
  for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
    try {
      Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination -TimeoutSec 120
      return
    } catch {
      if ($attempt -ge $MaxAttempts) {
        throw "Не удалось скачать $Url после $MaxAttempts попыток ($($_.Exception.Message)). Проверьте интернет/VPN и запустите установщик повторно."
      }
      Write-Warning "Попытка $attempt/$MaxAttempts не удалась для ${Url}: $($_.Exception.Message)"
      Start-Sleep -Seconds ([math]::Pow(2, $attempt - 1))
    }
  }
}

function Test-FreesmProcessesRunning([string]$LauncherExePath, [string]$InstanceDir) {
  try {
    $launcherProcs = @(Get-Process -Name 'FreesmLauncher' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path -eq $LauncherExePath })
    if ($launcherProcs.Count -gt 0) { return $true }
    $escapedInst = [regex]::Escape($InstanceDir)
    $javaProcs = @(Get-CimInstance -ClassName Win32_Process -Filter "Name='javaw.exe' OR Name='java.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -and $_.CommandLine -match $escapedInst })
    return ($javaProcs.Count -gt 0)
  } catch {
    return $false
  }
}

Assert-WindowsPathPart $InstanceName
if ($InstanceName -eq '.faloonai') { throw "Имя .faloonai зарезервировано для файлов установщика." }
$defaultPackUrl = "https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
if (-not $PackUrl -and -not $PackPath -and $PSScriptRoot) {
  $localCandidate = Join-Path (Split-Path $PSScriptRoot -Parent) "dist\FaloonAI-VanillaPlus-26.3.mrpack"
  if (Test-Path -LiteralPath $localCandidate -PathType Leaf) { $PackPath = $localCandidate }
}
if ($PackPath) {
  $packItem = Get-Item -LiteralPath $PackPath
  if ($packItem -isnot [IO.FileInfo]) { throw "PackPath должен указывать на файл .mrpack." }
  $mrpackFile = $packItem.FullName
  Write-Host "Источник модпака (локальный файл): $mrpackFile" -ForegroundColor Gray
} else {
  if (-not $PackUrl) { $PackUrl = $defaultPackUrl }
  if (-not (Test-HttpsUrl $PackUrl)) { throw "PackUrl должен быть HTTPS-адресом." }
  Write-Host "Источник модпака (URL): $PackUrl" -ForegroundColor Gray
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

  $targetLauncher = $Launcher
  if ($targetLauncher -eq 'Auto') {
    if ($MinecraftDir) {
      $targetLauncher = 'Minecraft'
    } elseif ($LauncherPath -or $LauncherDataDir) {
      $targetLauncher = 'Freesm'
    } elseif ($isInteractive) {
      $freesmDetected = [bool](Find-FreesmLauncher)
      $freesmHint = if ($freesmDetected) { "найден" } else { "установится сам" }
      Write-Host ""
      Write-Host "Выберите лаунчер для установки:" -ForegroundColor Cyan
      Write-Host "  [1] Freesm Launcher ($freesmHint, рекомендуется)"
      Write-Host "  [2] TLauncher (.minecraft)"
      Write-Host "  [3] Legacy Launcher (.minecraft)"
      Write-Host "  [4] Своя папка .minecraft"
      $lChoice = Read-Host "Введите номер [1]"
      switch ($lChoice.Trim()) {
        '2' { $targetLauncher = 'TLauncher' }
        '3' { $targetLauncher = 'Legacy' }
        '4' { $targetLauncher = 'Minecraft' }
        default { $targetLauncher = 'Freesm' }
      }
      if ($targetLauncher -in @('TLauncher', 'Legacy', 'Minecraft') -and -not $MinecraftDir) {
        $defaultMc = Join-Path $env:APPDATA '.minecraft'
        $customMc = Read-Host "Папка .minecraft [$defaultMc]"
        if (-not [string]::IsNullOrWhiteSpace($customMc)) {
          $MinecraftDir = $customMc.Trim().Trim('"')
        }
      }
    } else {
      $targetLauncher = 'Freesm'
    }
  }

  if ($isInteractive -and -not $PSBoundParameters.ContainsKey('GcMode') -and -not $PSBoundParameters.ContainsKey('JvmArgs')) {
    Write-Host ""
    Write-Host "Выберите режим Java GC:" -ForegroundColor Cyan
    Write-Host "  [1] G1GC (рекомендуется, максимальная стабильность)"
    Write-Host "  [2] ZGC (меньше микрофризов, но чувствителен к разгону RAM)"
    Write-Host "  [3] Без изменений (стандартные настройки лаунчера)"
    $gcChoice = Read-Host "Введите номер [1]"
    $GcMode = switch ($gcChoice.Trim()) {
      '2' { 'ZGC' }
      '3' { 'Default' }
      default { 'G1GC' }
    }
    $effectiveJvmArgs = (Resolve-InstanceJvmArgs -Mode $GcMode -CustomJvmArgs $JvmArgs).JvmArgs
  }

  if ($targetLauncher -in @('TLauncher', 'Legacy', 'Minecraft')) {
    $mcTarget = if ($MinecraftDir) { $MinecraftDir } else { Join-Path $env:APPDATA '.minecraft' }
    Write-Host "[2/4] Целевая папка ($targetLauncher): $mcTarget" -ForegroundColor Cyan
    [void][IO.Directory]::CreateDirectory($mcTarget)

    $installId = [guid]::NewGuid().ToString("N")
    $workRoot = Join-Path $mcTarget '.faloonai'
    $stageDir = Join-Path $workRoot "staging-$installId"
    $mcDir = Join-Path $stageDir "minecraft"
    [void][IO.Directory]::CreateDirectory($mcDir)

    Write-Host "[3/4] Скачивание файлов ($($files.Count) шт.) с проверкой SHA-512..." -ForegroundColor Cyan
    $i = 0
    foreach ($file in $files) {
      $i++
      $relPath = $file.path -replace '/', '\'
      $destPath = Join-Path $mcDir $relPath
      [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destPath))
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

    Write-Host "[4/4] Копирование файлов сборки и резервное копирование..." -ForegroundColor Cyan
    foreach ($overrides in @("overrides", "client-overrides")) {
      $overridesDir = Join-Path $extractDir $overrides
      if (Test-Path -LiteralPath $overridesDir -PathType Container) {
        Get-ChildItem -LiteralPath $overridesDir -Force | ForEach-Object {
          Copy-Item -LiteralPath $_.FullName -Destination $mcDir -Recurse -Force
        }
      }
    }

    $optionsPreserved = $PreserveOptions -and (Test-Path -LiteralPath (Join-Path $mcTarget 'options.txt') -PathType Leaf)
    if ($PSBoundParameters.ContainsKey('HardwareProfile') -or $isInteractive) {
      Apply-HardwareProfileToOverrides -McDir $mcDir -ProfileSettings $profileSettings -SkipOptions $optionsPreserved
    }

    $stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $backupDir = Join-Path $workRoot "backup_${stamp}_${installId}"
    $managedFolders = @('mods', 'config', 'resourcepacks', 'shaderpacks')
    foreach ($folder in $managedFolders) {
      $existing = Join-Path $mcTarget $folder
      if (Test-Path -LiteralPath $existing) {
        [void][IO.Directory]::CreateDirectory($backupDir)
        [IO.Directory]::Move($existing, (Join-Path $backupDir $folder))
      }
    }
    if (-not $optionsPreserved -and (Test-Path -LiteralPath (Join-Path $mcTarget 'options.txt') -PathType Leaf)) {
      [void][IO.Directory]::CreateDirectory($backupDir)
      Copy-Item -LiteralPath (Join-Path $mcTarget 'options.txt') -Destination (Join-Path $backupDir 'options.txt') -Force
    }
    if (Test-Path -LiteralPath $backupDir) {
      Write-Host "Резервная копия старых файлов: $backupDir" -ForegroundColor Yellow
    }

    Get-ChildItem -LiteralPath $mcDir -Force | ForEach-Object {
      if ($_.Name -eq 'options.txt' -and $optionsPreserved) { return }
      $dst = Join-Path $mcTarget $_.Name
      if ($_.PSIsContainer) {
        Copy-Item -LiteralPath $_.FullName -Destination $mcTarget -Recurse -Force
      } else {
        Copy-Item -LiteralPath $_.FullName -Destination $dst -Force
      }
    }

    $versionsDir = Join-Path $mcTarget 'versions'
    $fabricFound = $false
    if (Test-Path -LiteralPath $versionsDir -PathType Container) {
      $fabricFound = @(Get-ChildItem -LiteralPath $versionsDir -Directory | Where-Object { $_.Name -match 'fabric' -and $_.Name -match [regex]::Escape($mcVersion) }).Count -gt 0
    }
    Write-Host "Готово! Сборка установлена в: $mcTarget" -ForegroundColor Green
    if (-not $fabricFound) {
      Write-Warning "В '$versionsDir' не найден профиль Fabric $mcVersion ($fabricVersion). В $targetLauncher выберите версию 'Fabric $mcVersion' (Fabric Loader $fabricVersion) или установите её через https://fabricmc.net/use/installer/."
    }
    if ($effectiveJvmArgs) {
      Write-Host "Рекомендуемые JVM-аргументы для настроек $targetLauncher (RAM ${MinMemMB}–${MaxMemMB} МБ):" -ForegroundColor Cyan
      Write-Host "  $effectiveJvmArgs" -ForegroundColor White
    }
    return
  }

  Write-Host "[2/5] Проверка Freesm Launcher..." -ForegroundColor Cyan
  $launcherExe = Find-FreesmLauncher
  if (-not $launcherExe) {
    Write-Host "Freesm Launcher не найден. Поиск установщика на GitHub..." -ForegroundColor Yellow
    $architecture = $null
    try {
      $architecture = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    } catch { }
    if (-not $architecture) {
      $procArch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
      if ($procArch -match '(?i)ARM64') { $architecture = 'Arm64' }
      elseif ([Environment]::Is64BitOperatingSystem -or $procArch -match '(?i)AMD64|x64') { $architecture = 'X64' }
      else { $architecture = $procArch }
    }
    $assetPattern = switch ($architecture) {
      'X64' { '^FreesmLauncher-Windows-MSVC-Setup-.+\.exe$' }
      'Arm64' { '^FreesmLauncher-Windows-MSVC-arm64-Setup-.+\.exe$' }
      default { throw "Установка Freesm Launcher для архитектуры $architecture не поддерживается." }
    }
    $assetUrl = $null
    $assetDigest = $null
    try {
      $release = Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -Uri "https://api.github.com/repos/FreesmTeam/FreesmLauncher/releases/latest" -Headers @{ "User-Agent" = "FaloonAI-Installer" }
      $asset = $release.assets | Where-Object { $_.name -match $assetPattern } | Select-Object -First 1
      if ($asset) {
        $assetUrl = $asset.browser_download_url
        $assetDigest = $asset.digest
      }
    } catch {
      Write-Warning "api.github.com недоступен ($($_.Exception.Message)). Пробую резервный источник github.com..."
    }
    if (-not $assetUrl) {
      try {
        $relResp = Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 -Uri "https://github.com/FreesmTeam/FreesmLauncher/releases/latest" -Headers @{ "User-Agent" = "FaloonAI-Installer" }
        $relTag = ($relResp.BaseResponse.ResponseUri.AbsolutePath -split '/')[-1]
        $assetsHtml = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 -Uri "https://github.com/FreesmTeam/FreesmLauncher/releases/expanded_assets/$relTag" -Headers @{ "User-Agent" = "FaloonAI-Installer" }).Content
        $hrefs = @([regex]::Matches($assetsHtml, 'href="(/FreesmTeam/FreesmLauncher/releases/download/[^"]+\.exe)"') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
        $matchedHref = $hrefs | Where-Object { (Split-Path $_ -Leaf) -match $assetPattern } | Select-Object -First 1
        if ($matchedHref) {
          $assetUrl = "https://github.com$matchedHref"
        }
      } catch {
        throw "Не удалось скачать установщик Freesm Launcher ($($_.Exception.Message)). Установите Freesm Launcher вручную с https://freesmlauncher.org/ и запустите этот скрипт снова."
      }
    }
    if (-not $assetUrl) { throw "В релизе Freesm Launcher нет установщика для $architecture." }
    $installerPath = Join-Path $tempRoot "freesm-setup.exe"
    Save-WebFile $assetUrl $installerPath
    if ($assetDigest -match '^sha256:([a-f0-9]{64})$') {
      $expectedDigest = $Matches[1]
      if ((Get-FileHash -LiteralPath $installerPath -Algorithm SHA256).Hash -ne $expectedDigest) {
        throw "Контрольная сумма установщика Freesm Launcher не совпала."
      }
    }
    Write-Host "Автоматическая установка Freesm Launcher..." -ForegroundColor Yellow
    $setup = Start-Process -FilePath $installerPath -ArgumentList '/S' -Wait -PassThru
    for ($w = 0; $w -lt 20; $w++) {
      $launcherExe = Find-FreesmLauncher
      if ($launcherExe) { break }
      Start-Sleep -Milliseconds 500
    }
    if (-not $launcherExe) {
      Write-Warning "Тихая установка не завершилась автоматически (код $($setup.ExitCode)). Завершите мастер установки Freesm Launcher вручную..."
      $manualProc = Start-Process -FilePath $installerPath -PassThru
      while (-not $manualProc.HasExited) {
        Start-Sleep -Milliseconds 500
        $launcherExe = Find-FreesmLauncher
        if ($launcherExe) { break }
      }
      if (-not $launcherExe) {
        if ($manualProc.HasExited -and $manualProc.ExitCode -ne 0) {
          throw "Установщик Freesm Launcher завершился с кодом $($manualProc.ExitCode)."
        }
        $launcherExe = Find-FreesmLauncher
      }
    }
    if (-not $launcherExe) { throw "После установки FreesmLauncher.exe не найден. Проверьте путь установки." }
  }
  Write-Host "Найден: $launcherExe" -ForegroundColor Green

  $launcherRoot = Get-FreesmDataRoot $launcherExe
  $settings = Read-FreesmSettings $launcherRoot
  $instancesRoot = if ($settings.InstanceDir) {
    Resolve-FreesmPath $launcherRoot $settings.InstanceDir
  } else {
    Join-Path $launcherRoot 'instances'
  }
  $javaExe = $null
  if ($Launch -or $JavaPath) {
    $javaExe = Find-CompatibleJava $launcherRoot $settings.JavaPath
  } else {
    try {
      $javaExe = Find-CompatibleJava $launcherRoot $settings.JavaPath
    } catch {
      Write-Warning "Java 25+ не найдена — при первом запуске Freesm Launcher скачает её автоматически (1–2 мин)."
    }
  }
  $javaConfig = "`nAutomaticJava=true"
  if ($javaExe) {
    Write-Host "Java проверена: $javaExe" -ForegroundColor Green
    $javaIniPath = $javaExe.Replace([char]92, [char]47)
    $javaConfig = "`nOverrideJavaLocation=true`nAutomaticJava=false`n" + ('JavaPath="{0}"' -f $javaIniPath)
  }
  $workRoot = Join-Path $instancesRoot '.faloonai'
  $instDir = Join-Path $instancesRoot $InstanceName
  if ($instDir -match '[^\x00-\x7F]') {
    Write-Warning "Путь установки '$instDir' содержит нелатинские символы. При проблемах с запуском используйте portable Freesm Launcher в коротком пути (например, C:\Games\FreesmLauncher)."
  }
  $installId = [guid]::NewGuid().ToString("N")
  $stageDir = Join-Path $workRoot "staging-$installId"
  $mcDir = Join-Path $stageDir "minecraft"
  [void][IO.Directory]::CreateDirectory($mcDir)

  Write-Host "[3/5] Скачивание файлов ($($files.Count) шт.) с проверкой SHA-512..." -ForegroundColor Cyan
  $i = 0
  foreach ($file in $files) {
    $i++
    $relPath = $file.path -replace '/', '\'
    $destPath = Join-Path $mcDir $relPath
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destPath))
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
        cachedVersion = $LwjglVersion
        cachedVolatile = $true
        dependencyOnly = $true
        uid = "org.lwjgl3"
        version = $LwjglVersion
      },
      [ordered]@{
        cachedName = "Minecraft"
        cachedRequires = @(@{ suggests = $LwjglVersion; uid = "org.lwjgl3" })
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

  $selectedProfile = $HardwareProfile
  if ($isInteractive -and -not $PSBoundParameters.ContainsKey('HardwareProfile')) {
    $hw = Get-HardwareSummary
    $recommendedProfile = Resolve-HardwareProfile -Requested 'Auto' -Hardware $hw
    $defaultNum = switch ($recommendedProfile) { 'Low' { '1' } 'Balanced' { '2' } 'High' { '3' } }
    Write-Host ("Обнаружен ПК: {0} ГБ ОЗУ, {1}, {2} потоков -> Рекомендуемый профиль: {3}" -f $hw.RamGB, $hw.GpuName, $hw.LogicalCores, $recommendedProfile) -ForegroundColor Cyan
    $profAns = Read-Host "Выберите профиль [1=Low, 2=Balanced, 3=High] (Enter = $recommendedProfile [$defaultNum])"
    switch ($profAns.Trim()) {
      '1' { $selectedProfile = 'Low' }
      'low' { $selectedProfile = 'Low' }
      '2' { $selectedProfile = 'Balanced' }
      'balanced' { $selectedProfile = 'Balanced' }
      '3' { $selectedProfile = 'High' }
      'high' { $selectedProfile = 'High' }
      default { $selectedProfile = $recommendedProfile }
    }
  } elseif ($HardwareProfile -eq 'Auto') {
    $hw = Get-HardwareSummary
    $selectedProfile = Resolve-HardwareProfile -Requested 'Auto' -Hardware $hw
    Write-Host ("Автовыбор профиля ПК ({0} ГБ ОЗУ, {1}): {2}" -f $hw.RamGB, $hw.GpuName, $selectedProfile) -ForegroundColor Cyan
  }
  $profileSettings = Get-HardwareProfileSettings -ProfileName $selectedProfile
  if (-not $PSBoundParameters.ContainsKey('MinMemMB')) { $MinMemMB = $profileSettings.MinMemMB }
  if (-not $PSBoundParameters.ContainsKey('MaxMemMB')) { $MaxMemMB = $profileSettings.MaxMemMB }
  if ($MinMemMB -le 0 -or $MaxMemMB -lt $MinMemMB) {
    throw "Требуется 0 < MinMemMB <= MaxMemMB."
  }

  $jvmConfig = Resolve-InstanceJvmArgs -Mode $GcMode -CustomJvmArgs $JvmArgs
  $cfgLines = @(
    '[General]'
    'ConfigVersion=1.3'
    'InstanceType=OneSix'
    'OverrideMemory=true'
    "MinMemAlloc=$MinMemMB"
    "MaxMemAlloc=$MaxMemMB"
    ("OverrideJavaArgs={0}" -f $jvmConfig.Override.ToString().ToLowerInvariant())
  )
  if ($jvmConfig.Override) {
    $cfgLines += "JvmArgs=$($jvmConfig.Args)"
  }
  $instanceCfg = ($cfgLines -join "`r`n") + "`r`ndefault_name_placeholder$javaConfig"
  $instanceCfg = $instanceCfg.Replace("default_name_placeholder", "name=$InstanceName")
  [System.IO.File]::WriteAllText((Join-Path $stageDir "instance.cfg"), $instanceCfg, (New-Object System.Text.UTF8Encoding($false)))

  $backupDir = $null
  $maxBackups = 3
  $migrated = @()
  if (Test-Path -LiteralPath $instDir -PathType Container) {
    while (Test-FreesmProcessesRunning $launcherExe $instDir) {
      if ($isInteractive) {
        Read-Host "Обнаружен запущенный Freesm Launcher или Minecraft. Закройте их и нажмите Enter для продолжения" | Out-Null
      } else {
        throw "Закройте Freesm Launcher / Minecraft перед обновлением экземпляра '$InstanceName'."
      }
    }
    $oldMcDir = Join-Path $instDir 'minecraft'
    if (Test-Path -LiteralPath $oldMcDir -PathType Container) {
      if ($isInteractive -and -not $PSBoundParameters.ContainsKey('PreserveOptions') -and (Test-Path -LiteralPath (Join-Path $oldMcDir 'options.txt') -PathType Leaf)) {
        $preserveAns = Read-Host "Обнаружен существующий экземпляр. Сохранить ваши настройки игры (options.txt)? [Y/n]"
        if ([string]::IsNullOrWhiteSpace($preserveAns) -or $preserveAns.Trim() -match '^(?i:y|yes|д|да)$') {
          $PreserveOptions = $true
        }
      }
      $preserveItems = @('saves', 'screenshots', 'xaero', 'Distant_Horizons_server_data', 'servers.dat')
      if ($PreserveOptions) { $preserveItems += 'options.txt' }
      $migrated = @()
      foreach ($item in $preserveItems) {
        $srcItem = Join-Path $oldMcDir $item
        if (Test-Path -LiteralPath $srcItem) {
          $dstItem = Join-Path $mcDir $item
          Copy-Item -LiteralPath $srcItem -Destination $dstItem -Recurse -Force
          $migrated += $item
        }
      }
      if ($migrated.Count -gt 0) {
        Write-Host ("Перенесены данные профиля: {0}" -f ($migrated -join ', ')) -ForegroundColor Cyan
      }
    }
    $stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $backupDir = Join-Path $workRoot "${InstanceName}_backup_${stamp}_${installId}"
    [IO.Directory]::Move($instDir, $backupDir)
    Write-Host "Резервная копия: $backupDir" -ForegroundColor Yellow
  }
  $optionsPreserved = $PreserveOptions -and ($migrated -contains 'options.txt')
  if ($PSBoundParameters.ContainsKey('HardwareProfile') -or $isInteractive) {
    Apply-HardwareProfileToOverrides -McDir $mcDir -ProfileSettings $profileSettings -SkipOptions $optionsPreserved
  }
  try {
    [IO.Directory]::Move($stageDir, $instDir)
  } catch {
    if ($backupDir -and -not (Test-Path -LiteralPath $instDir)) {
      [IO.Directory]::Move($backupDir, $instDir)
    }
    throw
  }

  if (Test-Path -LiteralPath $workRoot -PathType Container) {
    $backupPrefix = "${InstanceName}_backup_"
    $oldBackups = @(
      Get-ChildItem -LiteralPath $workRoot -Directory -Force |
        Where-Object { $_.Name.StartsWith($backupPrefix, [StringComparison]::OrdinalIgnoreCase) } |
        Sort-Object Name -Descending |
        Select-Object -Skip $maxBackups
    )
    foreach ($oldBackup in $oldBackups) {
      Remove-Item -LiteralPath $oldBackup.FullName -Recurse -Force -ErrorAction Continue
    }
  }

  Write-Host "Готово! Экземпляр '$InstanceName' установлен в: $instDir" -ForegroundColor Green
  if ($isInteractive -and -not (Test-FreesmAccountExists $launcherRoot)) {
    Write-Host "В Freesm Launcher ещё не добавлен аккаунт (профиль)." -ForegroundColor Yellow
    Write-Host "Сейчас откроется лаунчер — добавьте учётную запись (Учётные записи -> Добавить)." -ForegroundColor Yellow
    $dirArgs = if ($LauncherDataDir) { '--dir="{0}"' -f $launcherRoot.Replace([char]92, [char]47) } else { "" }
    if ($dirArgs) {
      Start-Process -FilePath $launcherExe -ArgumentList $dirArgs -WorkingDirectory (Split-Path -LiteralPath $launcherExe)
    } else {
      Start-Process -FilePath $launcherExe -WorkingDirectory (Split-Path -LiteralPath $launcherExe)
    }
    Read-Host "После добавления профиля в лаунчере нажмите Enter для продолжения" | Out-Null
  }
  if (-not $Launch -and $isInteractive) {
    $launchAns = Read-Host "Запустить игру сейчас? [Y/n]"
    if ([string]::IsNullOrWhiteSpace($launchAns) -or $launchAns.Trim() -match '^(?i:y|yes|д|да)$') {
      $Launch = $true
    }
  }
  if ($Launch) {
    if ($isInteractive -and -not (Test-FreesmAccountExists $launcherRoot)) {
      Write-Warning "Аккаунт в Freesm Launcher не обнаружен — запустите '$InstanceName' вручную из лаунчера после добавления профиля."
    } else {
      $launchArguments = '--launch="{0}"' -f $InstanceName
      if ($LauncherDataDir) { $launchArguments += ' --dir="{0}"' -f $launcherRoot.Replace([char]92, [char]47) }
      Start-Process -FilePath $launcherExe -ArgumentList $launchArguments -WorkingDirectory (Split-Path -LiteralPath $launcherExe)
    }
  }
} finally {
  Write-Progress -Activity "Скачивание модпака" -Completed
  foreach ($directory in @($stageDir, $tempRoot)) {
    if ($directory -and (Test-Path -LiteralPath $directory -PathType Container)) {
      Remove-Item -LiteralPath $directory -Recurse -Force -ErrorAction Continue
    }
  }
}
