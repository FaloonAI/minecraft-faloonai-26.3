#!/usr/bin/env bash
set -euo pipefail

PACK_URL="https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest/download/FaloonAI-VanillaPlus-26.3.mrpack"
PACK_PATH=""
LAUNCHER="auto"
INSTANCE_NAME="FaloonAI 26.3"
MINECRAFT_DIR=""
PRESERVE_OPTIONS=0
DRY_RUN=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --pack-url) PACK_URL="$2"; shift 2 ;;
    --pack-path) PACK_PATH="$2"; shift 2 ;;
    --launcher) LAUNCHER="$2"; shift 2 ;;
    --instance-name) INSTANCE_NAME="$2"; shift 2 ;;
    --minecraft-dir) MINECRAFT_DIR="$2"; shift 2 ;;
    --preserve-options) PRESERVE_OPTIONS=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help)
      echo "Usage: $0 [--launcher auto|freesm|prism|tlauncher|legacy|minecraft] [--minecraft-dir PATH] [--instance-name NAME] [--pack-path FILE] [--pack-url URL] [--preserve-options] [--dry-run]"
      exit 0
      ;;
    *) echo "Unknown argument: $1" >&2; exit 1 ;;
  esac
done

for cmd in curl unzip python3 sha512sum; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Error: required command '$cmd' not found." >&2
    exit 1
  fi
done

TMP_DIR="$(mktemp -d)"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT

MRPACK="$TMP_DIR/pack.mrpack"
if [[ -n "$PACK_PATH" ]]; then
  cp "$PACK_PATH" "$MRPACK"
else
  echo "[1/4] Downloading modpack (.mrpack)..."
  curl -fsSL "$PACK_URL" -o "$MRPACK"
fi

EXTRACT_DIR="$TMP_DIR/extract"
mkdir -p "$EXTRACT_DIR"
unzip -q "$MRPACK" -d "$EXTRACT_DIR"

INDEX_JSON="$EXTRACT_DIR/modrinth.index.json"
if [[ ! -f "$INDEX_JSON" ]]; then
  echo "Error: modrinth.index.json not found in .mrpack" >&2
  exit 1
fi

read -r PACK_NAME PACK_VER MC_VER FABRIC_VER FILE_COUNT < <(
  python3 -c '
import json, sys
with open(sys.argv[1], "r", encoding="utf-8") as f:
    d = json.load(f)
deps = d.get("dependencies", {})
files = [x for x in d.get("files", []) if x.get("env", {}).get("client") != "unsupported"]
print(d.get("name", "Pack").replace(" ", "_"), d.get("versionId", "1.0.0"), deps.get("minecraft", ""), deps.get("fabric-loader", ""), len(files))
' "$INDEX_JSON"
)

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[DryRun] Verified: $PACK_NAME v$PACK_VER, client files: $FILE_COUNT, MC=$MC_VER, Fabric=$FABRIC_VER"
  exit 0
fi

detect_freesm_dir() {
  for p in "$HOME/.local/share/FreesmLauncher" "$HOME/.var/app/org.freesmlauncher.FreesmLauncher/data/FreesmLauncher"; do
    if [[ -d "$p" ]]; then echo "$p"; return 0; fi
  done
  return 1
}

detect_prism_dir() {
  for p in "$HOME/.local/share/PrismLauncher" "$HOME/.var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"; do
    if [[ -d "$p" ]]; then echo "$p"; return 0; fi
  done
  return 1
}

TARGET_LAUNCHER="$LAUNCHER"
LAUNCHER_ROOT=""
IS_INTERACTIVE=0
if [[ -t 0 && "$DRY_RUN" -eq 0 && "$LAUNCHER" == "auto" && -z "$MINECRAFT_DIR" ]]; then
  IS_INTERACTIVE=1
fi

if [[ "$TARGET_LAUNCHER" == "auto" ]]; then
  if [[ -n "$MINECRAFT_DIR" ]]; then
    TARGET_LAUNCHER="minecraft"
  elif [[ "$IS_INTERACTIVE" -eq 1 ]]; then
    DEFAULT_CHOICE="3"
    if LAUNCHER_ROOT="$(detect_freesm_dir)"; then
      DEFAULT_CHOICE="1"
    elif LAUNCHER_ROOT="$(detect_prism_dir)"; then
      DEFAULT_CHOICE="2"
    fi
    echo ""
    echo "Выберите лаунчер для установки:"
    echo "  [1] Freesm Launcher"
    echo "  [2] Prism Launcher"
    echo "  [3] TLauncher / Legacy Launcher (.minecraft)"
    read -r -p "Введите номер [$DEFAULT_CHOICE]: " L_CHOICE
    L_CHOICE="${L_CHOICE:-$DEFAULT_CHOICE}"
    case "$L_CHOICE" in
      1) TARGET_LAUNCHER="freesm" ;;
      2) TARGET_LAUNCHER="prism" ;;
      *) TARGET_LAUNCHER="minecraft" ;;
    esac
    if [[ "$TARGET_LAUNCHER" == "minecraft" ]]; then
      DEFAULT_MC="$HOME/.minecraft"
      read -r -p "Папка .minecraft [$DEFAULT_MC]: " CUSTOM_MC
      if [[ -n "$CUSTOM_MC" ]]; then
        MINECRAFT_DIR="$CUSTOM_MC"
      fi
    fi
    read -r -p "Сохранить текущие настройки игры (options.txt), если они есть? [y/N]: " OPT_CHOICE
    if [[ "$OPT_CHOICE" =~ ^[yYdDдД]$ ]]; then
      PRESERVE_OPTIONS=1
    fi
  elif LAUNCHER_ROOT="$(detect_freesm_dir)"; then
    TARGET_LAUNCHER="freesm"
  elif LAUNCHER_ROOT="$(detect_prism_dir)"; then
    TARGET_LAUNCHER="prism"
  else
    TARGET_LAUNCHER="minecraft"
  fi
fi

if [[ "$TARGET_LAUNCHER" == "freesm" || "$TARGET_LAUNCHER" == "prism" ]]; then
  if [[ -z "$LAUNCHER_ROOT" ]]; then
    if [[ "$TARGET_LAUNCHER" == "freesm" ]]; then
      LAUNCHER_ROOT="$(detect_freesm_dir || echo "$HOME/.local/share/FreesmLauncher")"
    else
      LAUNCHER_ROOT="$(detect_prism_dir || echo "$HOME/.local/share/PrismLauncher")"
    fi
  fi
  MC_TARGET="$LAUNCHER_ROOT/instances/$INSTANCE_NAME/minecraft"
else
  MC_TARGET="${MINECRAFT_DIR:-$HOME/.minecraft}"
fi

echo "[2/4] Target ($TARGET_LAUNCHER): $MC_TARGET"
mkdir -p "$MC_TARGET"

STAGE_MC="$TMP_DIR/stage_mc"
mkdir -p "$STAGE_MC"

echo "[3/4] Downloading $FILE_COUNT mods with SHA-512 verification..."
python3 - "$INDEX_JSON" "$STAGE_MC" <<'PY'
import json, os, sys, hashlib, urllib.request

index_path, stage_mc = sys.argv[1], sys.argv[2]
with open(index_path, "r", encoding="utf-8") as f:
    data = json.load(f)

files = [x for x in data.get("files", []) if x.get("env", {}).get("client") != "unsupported"]
for i, item in enumerate(files, 1):
    rel = item["path"].lstrip("/\\")
    dest = os.path.join(stage_mc, rel)
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    expected = item.get("hashes", {}).get("sha512", "").lower()
    ok = False
    for url in item.get("downloads", []):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "FaloonAI-Installer"})
            with urllib.request.urlopen(req, timeout=60) as resp, open(dest, "wb") as out:
                out.write(resp.read())
            if expected:
                h = hashlib.sha512()
                with open(dest, "rb") as rf:
                    for chunk in iter(lambda: rf.read(65536), b""):
                        h.update(chunk)
                if h.hexdigest().lower() != expected:
                    raise ValueError("SHA512 mismatch")
            ok = True
            break
        except Exception as e:
            print(f"Warning: {rel} from {url} failed: {e}", file=sys.stderr)
    if not ok:
        raise SystemExit(f"Failed to download verified file: {rel}")
    if i % 10 == 0 or i == len(files):
        print(f"  [{i}/{len(files)}] downloaded")
PY

echo "[4/4] Copying overrides and updating files..."
for ov in overrides client-overrides; do
  if [[ -d "$EXTRACT_DIR/$ov" ]]; then
    cp -a "$EXTRACT_DIR/$ov/." "$STAGE_MC/"
  fi
done

BACKUP_DIR="$MC_TARGET/.faloonai/backup_$(date +%Y%m%d_%H%M%S)"
for folder in mods config resourcepacks shaderpacks; do
  if [[ -d "$MC_TARGET/$folder" ]]; then
    mkdir -p "$BACKUP_DIR"
    mv "$MC_TARGET/$folder" "$BACKUP_DIR/$folder"
  fi
done

if [[ "$PRESERVE_OPTIONS" -eq 1 && -f "$MC_TARGET/options.txt" ]]; then
  rm -f "$STAGE_MC/options.txt"
fi

cp -a "$STAGE_MC/." "$MC_TARGET/"

if [[ "$TARGET_LAUNCHER" == "freesm" || "$TARGET_LAUNCHER" == "prism" ]]; then
  INST_DIR="$(dirname "$MC_TARGET")"
  if [[ ! -f "$INST_DIR/instance.cfg" ]]; then
    cat > "$INST_DIR/instance.cfg" <<EOF
InstanceType=OneSix
name=$INSTANCE_NAME
OverrideMemory=true
MinMemAlloc=4096
MaxMemAlloc=6144
OverrideJavaArgs=true
JvmArgs=-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M
EOF
  fi
fi

echo "Done! Installed to: $MC_TARGET"
if [[ "$TARGET_LAUNCHER" != "freesm" && "$TARGET_LAUNCHER" != "prism" ]]; then
  echo "Note: Make sure Fabric Loader $FABRIC_VER for Minecraft $MC_VER is selected in $TARGET_LAUNCHER."
  echo "Recommended JVM args: -Xms4096M -Xmx6144M -XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M"
fi
