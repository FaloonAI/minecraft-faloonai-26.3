param(
  [string]$InstancePath = "$env:APPDATA\FreesmLauncher\instances\26.3 Fabric\minecraft",
  [string]$OutputMrpack = (Join-Path (Split-Path $PSScriptRoot -Parent) "dist\FaloonAI-VanillaPlus-26.3.mrpack"),
  [string]$PackVersion = "1.0.0"
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

if (-not (Test-Path "$InstancePath\mods")) {
  throw "Mods folder not found: $InstancePath\mods"
}

$outDir = Split-Path $OutputMrpack -Parent
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

# Collect mods (exclude controlify and e4mc)
$jars = Get-ChildItem "$InstancePath\mods\*.jar" | Where-Object { $_.Name -notmatch '^(controlify|e4mc)' } | Sort-Object Name
$hashes = @()
$byHash = @{}
foreach ($j in $jars) {
  $h512 = (Get-FileHash -Path $j.FullName -Algorithm SHA512).Hash.ToLower()
  $h1 = (Get-FileHash -Path $j.FullName -Algorithm SHA1).Hash.ToLower()
  $hashes += $h512
  $byHash[$h512] = @{ name=$j.Name; path=$j.FullName; sha1=$h1; sha512=$h512; size=$j.Length }
}

$body = @{ hashes=$hashes; algorithm='sha512' } | ConvertTo-Json -Depth 3
$resp = Invoke-RestMethod -Method Post -Uri 'https://api.modrinth.com/v2/version_files' -ContentType 'application/json' -Body $body

$filesArray = @()
$overrideMods = @()

foreach ($h in $hashes) {
  $local = $byHash[$h]
  if ($resp.PSObject.Properties.Name -contains $h) {
    $ver = $resp.$h
    $fileObj = $ver.files | Where-Object { $_.hashes.sha512 -eq $h } | Select-Object -First 1
    if (-not $fileObj) { $fileObj = $ver.files[0] }
    $filesArray += [ordered]@{
      path = "mods/$($local.name)"
      hashes = [ordered]@{
        sha1 = $fileObj.hashes.sha1
        sha512 = $fileObj.hashes.sha512
      }
      env = [ordered]@{
        client = "required"
        server = "unsupported"
      }
      downloads = @($fileObj.url)
      fileSize = [int64]$fileObj.size
    }
  } else {
    $overrideMods += $local
  }
}

$mcVersion = "26.3"
$fabricVersion = "0.20.1"
$mmcPackPath = Join-Path (Split-Path $InstancePath -Parent) 'mmc-pack.json'
if (Test-Path -LiteralPath $mmcPackPath -PathType Leaf) {
  $mmcPack = Get-Content -LiteralPath $mmcPackPath -Encoding UTF8 -Raw | ConvertFrom-Json
  $mcComp = $mmcPack.components | Where-Object { $_.uid -eq 'net.minecraft' } | Select-Object -First 1
  $fabricComp = $mmcPack.components | Where-Object { $_.uid -eq 'net.fabricmc.fabric-loader' } | Select-Object -First 1
  if ($mcComp.version) { $mcVersion = $mcComp.version }
  if ($fabricComp.version) { $fabricVersion = $fabricComp.version }
}

$index = [ordered]@{
  formatVersion = 1
  game = "minecraft"
  versionId = $PackVersion
  name = "FaloonAI Vanilla+ $mcVersion"
  summary = "Optimized Fabric $mcVersion Vanilla+ client pack (Fabulously Optimized + Distant Horizons + Chunksmith + QoL)"
  dependencies = [ordered]@{
    minecraft = $mcVersion
    "fabric-loader" = $fabricVersion
  }
  files = $filesArray
}

$staging = Join-Path $env:TEMP ("mrpack_build_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path "$staging\overrides" -Force | Out-Null

try {
  $indexJson = $index | ConvertTo-Json -Depth 8
  [System.IO.File]::WriteAllText("$staging\modrinth.index.json", $indexJson, (New-Object System.Text.UTF8Encoding($false)))

  # Copy options.txt (strip lastServer for privacy)
  $optSrc = Join-Path $InstancePath 'options.txt'
  if (Test-Path $optSrc) {
    $optLines = Get-Content $optSrc | ForEach-Object { if ($_ -match '^lastServer:') { 'lastServer:' } else { $_ } }
    [System.IO.File]::WriteAllLines("$staging\overrides\options.txt", $optLines, (New-Object System.Text.UTF8Encoding($false)))
  }

  # Copy config/ excluding cache/logs
  if (Test-Path "$InstancePath\config") {
    $cfgDest = "$staging\overrides\config"
    New-Item -ItemType Directory -Path $cfgDest -Force | Out-Null
    Get-ChildItem "$InstancePath\config" -Force | Where-Object {
      $_.Name -notin @('.puzzle_cache', 'crash_assistant')
    } | ForEach-Object {
      Copy-Item $_.FullName -Destination (Join-Path $cfgDest $_.Name) -Recurse -Force
    }
  }

  # Copy resourcepacks/ and shaderpacks/
  foreach ($dir in @('resourcepacks', 'shaderpacks')) {
    $srcDir = Join-Path $InstancePath $dir
    if (Test-Path $srcDir) {
      Copy-Item $srcDir -Destination "$staging\overrides\$dir" -Recurse -Force
    }
  }

  # Copy any non-Modrinth mods into overrides/mods/
  if ($overrideMods.Count -gt 0) {
    New-Item -ItemType Directory -Path "$staging\overrides\mods" -Force | Out-Null
    foreach ($om in $overrideMods) {
      Copy-Item $om.path "$staging\overrides\mods\$($om.name)" -Force
    }
  }

  if (Test-Path $OutputMrpack) { Remove-Item $OutputMrpack -Force }
  [System.IO.Compression.ZipFile]::CreateFromDirectory($staging, $OutputMrpack, [System.IO.Compression.CompressionLevel]::Optimal, $false)

  $outInfo = Get-Item $OutputMrpack
  Write-Output "BUILT_MRPACK: $($outInfo.FullName) ($($outInfo.Length) bytes)"
  Write-Output "Modrinth CDN mods: $($filesArray.Count), Override mods: $($overrideMods.Count)"
} finally {
  if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
}
