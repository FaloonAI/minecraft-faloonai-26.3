param([string]$JavaExe = "")

if (-not $JavaExe) {
  $javaCandidates = @()
  if ($env:JAVA_HOME) { $javaCandidates += (Join-Path $env:JAVA_HOME 'bin\java.exe') }
  $freesmJavaDir = Join-Path $env:APPDATA 'FreesmLauncher\java'
  if (Test-Path -LiteralPath $freesmJavaDir -PathType Container) {
    $javaCandidates += Get-ChildItem -LiteralPath $freesmJavaDir -Directory | ForEach-Object { Join-Path $_.FullName 'bin\java.exe' }
  }
  $javaCandidates += (Get-Command java.exe -All -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source)
  $JavaExe = $javaCandidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
}
if (-not $JavaExe) { throw 'Java 25+ executable not found. Pass -JavaExe or set JAVA_HOME.' }

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$installer = Join-Path (Split-Path $PSScriptRoot -Parent) 'scripts\install-client.ps1'
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('faloonai-ci-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($testRoot)
$originalAppData = $env:APPDATA
$originalDataRoot = $env:FREESMLAUNCHER_DATA_DIR

function Assert-True([bool]$Condition, [string]$Message) {
  if (-not $Condition) { throw $Message }
}

function Assert-InstallFailure([hashtable]$Parameters, [string]$Expected) {
  try {
    & $installer @Parameters
  } catch {
    if ($_.Exception.Message -like $Expected) { return }
    throw
  }
  throw "Expected installer failure matching $Expected"
}

function Invoke-WebRequest {
  param([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile, [int]$TimeoutSec)
  $requestedUrls.Add($Uri)
  switch ($Uri) {
    'https://test.invalid/mirror' { [IO.File]::WriteAllText($OutFile, $payload) }
    'https://test.invalid/primary' { [IO.File]::WriteAllText($OutFile, 'corrupt') }
    'https://test.invalid/flaky' {
      $flakyState.Attempts++
      if ($flakyState.Attempts -eq 1) { throw 'Transient network error' }
      [IO.File]::WriteAllText($OutFile, $payload)
    }
    default { throw "Unexpected network access: $Uri" }
  }
}

function Start-Process {
  param([string]$FilePath, [string]$ArgumentList, [string]$WorkingDirectory)
  $launches.Add(@{ File = $FilePath; Arguments = $ArgumentList; Directory = $WorkingDirectory })
}

function New-TestPack([string]$Name, [string]$FilePath, [string[]]$Urls) {
  $archiveDir = Join-Path $testRoot "$Name-source"
  [void][IO.Directory]::CreateDirectory((Join-Path $archiveDir 'overrides'))
  [void][IO.Directory]::CreateDirectory((Join-Path $archiveDir 'client-overrides'))
  Set-Content -LiteralPath (Join-Path $archiveDir 'overrides\options.txt') -Value 'base'
  Set-Content -LiteralPath (Join-Path $archiveDir 'client-overrides\options.txt') -Value 'client'
  $index = @{
    formatVersion = 1
    game = 'minecraft'
    name = 'Test Pack'
    versionId = '1'
    dependencies = @{ minecraft = '26.3'; 'fabric-loader' = '0.20.1' }
    files = @(
      @{ path = $FilePath; hashes = @{ sha512 = $hash }; downloads = $Urls },
      @{ path = 'mods/server.jar'; env = @{ client = 'unsupported' } }
    )
  }
  $index | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $archiveDir 'modrinth.index.json') -Encoding UTF8
  $pack = Join-Path $testRoot "$Name.mrpack"
  [IO.Compression.ZipFile]::CreateFromDirectory($archiveDir, $pack)
  return $pack
}

try {
  $env:APPDATA = Join-Path $testRoot 'default profile'
  $env:FREESMLAUNCHER_DATA_DIR = $null
  $payload = 'verified test download'
  $payloadFile = Join-Path $testRoot 'payload.txt'
  [IO.File]::WriteAllText($payloadFile, $payload)
  $hash = (Get-FileHash -LiteralPath $payloadFile -Algorithm SHA512).Hash
  $requestedUrls = [Collections.Generic.List[string]]::new()
  $launches = [Collections.Generic.List[hashtable]]::new()
  $flakyState = @{ Attempts = 0 }

  $launcherDir = Join-Path $testRoot 'Freesm portable'
  $portableRoot = Join-Path $launcherDir 'UserData'
  [void][IO.Directory]::CreateDirectory($portableRoot)
  $launcher = Join-Path $launcherDir 'FreesmLauncher.exe'
  [IO.File]::WriteAllText($launcher, 'launcher stub')
  $dataRoot = Join-Path $testRoot 'custom data'
  [void][IO.Directory]::CreateDirectory($dataRoot)
  $instances = Join-Path $testRoot 'custom instances'
  $config = Join-Path $dataRoot 'freesmlauncher.cfg'
  $configuredJavaPath = ([IO.Path]::GetFullPath($JavaExe)).Replace([char]92, [char]47)
  Set-Content -LiteralPath $config -Encoding UTF8 -Value @(
    ('InstanceDir="{0}"' -f $instances.Replace([char]92, [char]47)),
    ('JavaPath="{0}"' -f $configuredJavaPath)
  )

  $pack = New-TestPack 'valid' 'mods/test.jar' @('https://test.invalid/primary','https://test.invalid/mirror')
  $badHash = New-TestPack 'corrupt' 'mods/test.jar' @('https://test.invalid/primary')
  $badPath = New-TestPack 'invalid' '../outside.jar' @('https://test.invalid/mirror')
  $common = @{ LauncherPath = $launcher; LauncherDataDir = $dataRoot; InstanceName = 'CI test' }

  $source = [IO.File]::ReadAllText($installer)
  & ([scriptblock]::Create(([char]0xFEFF + $source).TrimStart([char]0xFEFF))) -PackPath $pack -DryRun
  Assert-True ($requestedUrls.Count -eq 0) 'DryRun downloaded dependencies'

  Assert-InstallFailure ($common + @{ PackPath = $badPath }) "*'..'*"
  Assert-True ($requestedUrls.Count -eq 0) 'Invalid index started downloading files'

  $env:FREESMLAUNCHER_DATA_DIR = Join-Path $testRoot 'lower priority data'
  & $installer @common -PackPath $pack -Launch
  $env:FREESMLAUNCHER_DATA_DIR = $null
  $instance = Join-Path $instances 'CI test'
  $game = Join-Path $instance 'minecraft'
  $verified = Get-Content -LiteralPath (Join-Path $game 'mods\test.jar')
  Assert-True ($verified -eq $payload) 'Verified mirror file is missing'
  Assert-True ((Get-Content -LiteralPath (Join-Path $game 'options.txt')) -eq 'client') 'Client override did not win'
  Assert-True ($requestedUrls.Count -eq 2) 'Expected primary and mirror requests only'
  $instanceConfig = Get-Content -LiteralPath (Join-Path $instance 'instance.cfg')
  Assert-True ($instanceConfig -contains ('JavaPath="{0}"' -f $configuredJavaPath)) 'Checked Java was not written to the instance'
  Assert-True ($instanceConfig -contains 'AutomaticJava=false') 'Freesm can replace checked Java'
  $launchArgs = '--launch="CI test" --dir="{0}"' -f $dataRoot.Replace([char]92, [char]47)
  Assert-True ($launches.Count -eq 1 -and $launches[0].File -eq $launcher -and
    $launches[0].Arguments -eq $launchArgs -and $launches[0].Directory -eq $launcherDir) 'Incorrect Freesm invocation'

  $save = Join-Path $game 'test-world.txt'
  Set-Content -LiteralPath $save -Value 'keep me'
  Assert-InstallFailure ($common + @{ PackPath = $pack; Launch = $true; JavaPath = "$env:SystemRoot\System32\where.exe" }) 'JavaPath *Java 25*'
  Assert-True ($launches.Count -eq 1 -and $requestedUrls.Count -eq 2) 'Invalid Java triggered a launch or download'
  Assert-InstallFailure ($common + @{ PackPath = $badHash }) '*mods\test.jar*'
  Assert-True ((Get-Content -LiteralPath $save) -eq 'keep me') 'Failed download modified the existing profile'

  & $installer @common -PackPath $pack
  $backups = @(Get-ChildItem -LiteralPath (Join-Path $instances '.faloonai') -Directory -Force)
  Assert-True ($backups.Count -eq 1) 'Expected one backup and no staging directories'
  Assert-True ((Get-Content -LiteralPath (Join-Path $backups[0].FullName 'minecraft\test-world.txt')) -eq 'keep me') 'Backup lost the existing profile'

  Set-Content -LiteralPath (Join-Path $portableRoot 'freesmlauncher.cfg') -Value 'InstanceDir=Relative Instances'
  & $installer -PackPath $pack -LauncherPath $launcher
  Assert-True (Test-Path -LiteralPath (Join-Path $portableRoot 'Relative Instances\FaloonAI 26.3\instance.cfg')) 'Portable UserData or relative InstanceDir ignored'

  $env:FREESMLAUNCHER_DATA_DIR = Join-Path $testRoot 'environment data'
  & $installer -PackPath $pack -LauncherPath $launcher
  Assert-True (Test-Path -LiteralPath (Join-Path $env:FREESMLAUNCHER_DATA_DIR 'instances\FaloonAI 26.3\instance.cfg')) 'Freesm data directory environment variable ignored'
  $env:FREESMLAUNCHER_DATA_DIR = $null
  $legacyPortableDir = Join-Path $testRoot 'legacy portable'
  [void][IO.Directory]::CreateDirectory($legacyPortableDir)
  [IO.File]::WriteAllText((Join-Path $legacyPortableDir 'portable.txt'), '')
  $legacyLauncher = Join-Path $legacyPortableDir 'FreesmLauncher.exe'
  [IO.File]::WriteAllText($legacyLauncher, 'launcher stub')
  & $installer -PackPath $pack -LauncherPath $legacyLauncher
  Assert-True (Test-Path -LiteralPath (Join-Path $legacyPortableDir 'instances\FaloonAI 26.3\instance.cfg')) 'Portable marker ignored'

  # Verify profile data migration and backup rotation (max 3 backups)
  $worldDir = Join-Path $game 'saves\MyWorld'
  [void][IO.Directory]::CreateDirectory($worldDir)
  [IO.File]::WriteAllText((Join-Path $worldDir 'level.dat'), 'world data')
  [IO.File]::WriteAllText((Join-Path $game 'servers.dat'), 'server list')
  for ($n = 1; $n -le 4; $n++) {
    Start-Sleep -Milliseconds 1100
    & $installer @common -PackPath $pack
  }
  Assert-True ((Get-Content -LiteralPath (Join-Path $game 'saves\MyWorld\level.dat')) -eq 'world data') 'World save was not migrated across reinstall'
  Assert-True ((Get-Content -LiteralPath (Join-Path $game 'servers.dat')) -eq 'server list') 'servers.dat was not migrated across reinstall'
  $rotatedBackups = @(Get-ChildItem -LiteralPath (Join-Path $instances '.faloonai') -Directory -Force |
    Where-Object { $_.Name.StartsWith('CI test_backup_', [StringComparison]::OrdinalIgnoreCase) })
  Assert-True ($rotatedBackups.Count -eq 3) "Expected 3 rotated backups, got $($rotatedBackups.Count)"

  # Verify transient download retry
  $flakyPack = New-TestPack 'flaky' 'mods/test.jar' @('https://test.invalid/flaky')
  $flakyState.Attempts = 0
  & $installer @common -PackPath $flakyPack
  Assert-True ($flakyState.Attempts -eq 2) "Expected 2 attempts for flaky URL, got $($flakyState.Attempts)"

  # Verify -PreserveOptions keeps player's options.txt across reinstall
  [IO.File]::WriteAllText((Join-Path $game 'options.txt'), 'player custom options')
  & $installer @common -PackPath $pack -PreserveOptions
  Assert-True ((Get-Content -LiteralPath (Join-Path $game 'options.txt')) -eq 'player custom options') 'PreserveOptions did not keep existing options.txt'

  # Verify -HardwareProfile Low tunes memory and overrides without UTF-8 BOM
  $hwPack = Join-Path $testRoot 'hw-profile.mrpack'
  $hwIdx = @{
    formatVersion = 1; game = 'minecraft'; versionId = '1'; name = 'HW Pack'
    dependencies = @{ minecraft = '26.3'; 'fabric-loader' = '0.20.1' }
    files = @(@{
      path = 'mods/test.jar'; hashes = @{ sha512 = $hash }
      env = @{ client = 'required'; server = 'unsupported' }
      downloads = @('https://test.invalid/mirror'); fileSize = $payloadBytes.Length
    })
  } | ConvertTo-Json -Depth 6
  $hwZip = [IO.Compression.ZipFile]::Open($hwPack, 'Create')
  try {
    $e = $hwZip.CreateEntry('modrinth.index.json')
    $s = $e.Open(); $w = [IO.StreamWriter]::new($s); $w.Write($hwIdx); $w.Dispose(); $s.Dispose()
    $entries = @{
      'overrides/options.txt' = "version:5023`nrenderDistance:10`nsimulationDistance:6`nparticles:0`nentityDistanceScaling:1.0`nbiomeBlendRadius:2`nmipmapLevels:4`n"
      'overrides/config/DistantHorizons.toml' = "lodChunkRenderDistanceRadius = 128`nverticalQuality = `"MEDIUM`"`nhorizontalQuality = `"MEDIUM`"`nenableSsao = true`n"
      'overrides/config/iris.properties' = "shaderPack=MakeUp-UltraFast-9.6b.zip`nenableShaders=false`n"
    }
    foreach ($k in $entries.Keys) {
      $oe = $hwZip.CreateEntry($k)
      $os = $oe.Open(); $ow = [IO.StreamWriter]::new($os); $ow.Write($entries[$k]); $ow.Dispose(); $os.Dispose()
    }
  } finally { $hwZip.Dispose() }

  $hwInstName = 'HW Low Test'
  & $installer -PackPath $hwPack -InstanceName $hwInstName -LauncherPath $launcher -LauncherDataDir $dataRoot -JavaPath $configuredJavaPath -HardwareProfile Low
  $hwInstDir = Join-Path $instances $hwInstName
  $hwMcDir = Join-Path $hwInstDir 'minecraft'
  $hwCfg = Get-Content -LiteralPath (Join-Path $hwInstDir 'instance.cfg')
  Assert-True ($hwCfg -contains 'MinMemAlloc=2048' -and $hwCfg -contains 'MaxMemAlloc=4096') 'Low profile memory not applied'
  $hwOpt = Get-Content -LiteralPath (Join-Path $hwMcDir 'options.txt') -Raw
  Assert-True ($hwOpt -match '(?m)^renderDistance:6$' -and $hwOpt -match '(?m)^particles:2$') 'Low profile options.txt not applied'
  $hwDh = Get-Content -LiteralPath (Join-Path $hwMcDir 'config\DistantHorizons.toml') -Raw
  Assert-True ($hwDh -match 'lodChunkRenderDistanceRadius = 64' -and $hwDh -match 'verticalQuality = "LOW"' -and $hwDh -match 'enableSsao = false') 'Low profile DH config not applied'
  $hwIris = Get-Content -LiteralPath (Join-Path $hwMcDir 'config\iris.properties') -Raw
  Assert-True ($hwIris -match 'shaderPack=Mellow v3\.5\.1\.zip') 'Low profile shaderPack not applied'
  foreach ($noBomFile in @('options.txt', 'config\DistantHorizons.toml', 'config\iris.properties')) {
    $bytes = [IO.File]::ReadAllBytes((Join-Path $hwMcDir $noBomFile))
    Assert-True (-not ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF)) "Unexpected UTF-8 BOM in $noBomFile"
  }

  # Verify GcMode (default G1GC, ZGC, Default) and custom JvmArgs
  Assert-True ($hwCfg -contains 'OverrideJavaArgs=true') 'Default GcMode did not enable OverrideJavaArgs'
  Assert-True (($hwCfg | Where-Object { $_ -like 'JvmArgs=-XX:+UseG1GC*' }).Count -eq 1) 'Default GcMode did not write G1GC args'

  & $installer @common -PackPath $pack -GcMode ZGC
  $zgcCfg = Get-Content -LiteralPath (Join-Path $instance 'instance.cfg')
  Assert-True ($zgcCfg -contains 'OverrideJavaArgs=true' -and $zgcCfg -contains 'JvmArgs=-XX:+UseZGC -XX:+AlwaysPreTouch') 'GcMode ZGC did not write ZGC args'

  & $installer @common -PackPath $pack -GcMode Default
  $defCfg = Get-Content -LiteralPath (Join-Path $instance 'instance.cfg')
  Assert-True ($defCfg -contains 'OverrideJavaArgs=false' -and ($defCfg | Where-Object { $_ -like 'JvmArgs=*' }).Count -eq 0) 'GcMode Default should not write JvmArgs'

  & $installer @common -PackPath $pack -JvmArgs '-XX:+UseG1GC -Xmx6G'
  $customCfg = Get-Content -LiteralPath (Join-Path $instance 'instance.cfg')
  Assert-True ($customCfg -contains 'OverrideJavaArgs=true' -and $customCfg -contains 'JvmArgs=-XX:+UseG1GC -Xmx6G') 'Custom JvmArgs did not override GcMode'

  # Verify TLauncher / Legacy Launcher (.minecraft) installation and backup
  $tlDir = Join-Path (Split-Path $instances -Parent) 'tl-minecraft'
  New-Item -ItemType Directory -Path (Join-Path $tlDir 'mods') -Force | Out-Null
  Set-Content -LiteralPath (Join-Path $tlDir 'mods\old-mod.jar') -Value 'old'
  New-Item -ItemType Directory -Path (Join-Path $tlDir 'saves\world1') -Force | Out-Null
  & $installer -PackPath $pack -Launcher TLauncher -MinecraftDir $tlDir
  Assert-True (Test-Path -LiteralPath (Join-Path $tlDir 'mods\test.jar') -PathType Leaf) 'TLauncher mode did not install mod'
  Assert-True (-not (Test-Path -LiteralPath (Join-Path $tlDir 'mods\old-mod.jar'))) 'TLauncher mode did not replace old mods'
  Assert-True (Test-Path -LiteralPath (Join-Path $tlDir 'saves\world1') -PathType Container) 'TLauncher mode did not preserve saves'
  $tlBackups = @(Get-ChildItem -LiteralPath (Join-Path $tlDir '.faloonai') -Directory -Filter 'backup_*')
  Assert-True ($tlBackups.Count -eq 1) 'TLauncher mode did not create backup'

  Write-Host 'Installer checks passed.'
} finally {
  $env:APPDATA = $originalAppData
  $env:FREESMLAUNCHER_DATA_DIR = $originalDataRoot
  # The root is a dedicated GUID directory created under this process's temporary directory.
  [IO.Directory]::Delete($testRoot, $true)
}
