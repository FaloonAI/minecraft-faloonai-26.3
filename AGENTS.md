# AGENTS.md — FaloonAI Vanilla+ 26.3

Проектная инструкция для ИИ-агентов, работающих с репозиторием `minecraft-faloonai-26.3`.

## Обзор проекта
- **Цель:** Клиентская сборка **Minecraft 26.3 (Fabric 0.20.1)**, автономные `.exe`-установщики на Rust (`Win10/11` и `Win7/8/8.1`) и вспомогательные скрипты под **Windows** и **Linux** для **Freesm Launcher**, **Prism Launcher**, **Modrinth App**, **CurseForge App**, **TLauncher**, **Legacy Launcher** и `.minecraft`.
- **Сервер:** PaperMC `26.3-277` на Aternos (`faloonai`), детали и список плагинов — в `docs/server-optimization.md` (файл локальный, в `.gitignore`).

## Ключевые файлы
- `pack.json` — единый конфиг сборки (`instanceName`, `sourceInstancePath`, `lwjglVersion`, `excludeMods`, `excludeConfigDirs`).
- `scripts/build-mrpack.ps1` — сборка `dist/FaloonAI-VanillaPlus-26.3.mrpack` из эталонного инстанса.
- `installer/` — Rust Cargo workspace автономных установщиков:
  - `crates/faloonai-core` — общая логика (определение железа, профили `Potato`/`Low`/`Balanced`/`High`, 7 лаунчеров, `.mrpack`, системные оптимизации, обновления `Stable`/`Beta`).
  - `crates/installer-modern` (`faloonai-installer.exe`) — GUI (`eframe`) и CLI для Windows 10/11.
  - `crates/installer-legacy` (`faloonai-installer-legacy.exe`) — GUI (`native-windows-gui`) и CLI для Windows 7/8/8.1.
- `scripts/install-client.ps1` — PowerShell-установщик для Windows (PowerShell 5.1+, интерактивное меню и CLI-флаги `-Launcher`, `-GcMode`, `-HardwareProfile` и др.).
- `scripts/install-client.sh` — установщик для Linux (Bash + `curl`, `unzip`, `python3`, `sha512sum`).
- `scripts/release.ps1` / `scripts/release.bat` — полный цикл релиза (`build-mrpack.ps1` -> `-DryRun` -> тесты -> коммит -> тег `vX.Y.Z` -> `git push`).
- `tests/install-client.Tests.ps1` — автотесты установщика (проверяют `.mrpack`, бэкапы, профили железа, режимы GC и установку в `.minecraft`).
- `.github/workflows/release.yml` — при пуше тега `v*` проверяет тесты PowerShell и Rust, собирает `faloonai-installer.exe` / `faloonai-installer-legacy.exe` и публикует релиз в GitHub Releases (с `--prerelease` для тегов `-beta`).

## Обязательные проверки перед коммитом
1. После любых правок в `installer/`:
   ```powershell
   cd installer; cargo test --workspace
   ```
2. После любых правок в `scripts/install-client.ps1` или `pack.json`:
   ```powershell
   .\tests\install-client.Tests.ps1
   ```
3. После изменений в составе модов/конфигов эталонного инстанса:
   ```powershell
   .\scripts\build-mrpack.ps1 -PackVersion <X.Y.Z>
   .\scripts\install-client.ps1 -DryRun
   ```

## Правила и ограничения
- **Shell (Windows):** команды запускаются в PowerShell; не использовать `&&` и `||` (использовать `;` и проверку `$LASTEXITCODE`).
- **Кодировка:** `options.txt`, `DistantHorizons.toml` и `iris.properties`, генерируемые установщиком, должны сохраняться в UTF-8 **без BOM** (проверяется в `tests/install-client.Tests.ps1`).
- **Java / GC:** по умолчанию используется `G1GC` (из-за нестабильности `ZGC` на отдельных системах); старые флаги `Aikar` не добавлять.
- **Сервер Aternos:** не перезапускать сервер и не менять состав плагинов без явного подтверждения пользователя.

<!-- antislop:start -->
## antislop
For UI, copy, people, mobile layout, code comments, or a pixel clone from a reference, read these installed skill files directly (use these paths even if a same-named global skill exists):
- Core filter, UI, copy, or code comments: `antislop`: `.agents/skills/antislop/SKILL.md`
Before starting UI, web, copy, or code comment work, follow the core's "Two Usage Modes" section in strict order: explicit session instruction first, then global preference, then ask. A session instruction always wins. For a resolved mode, say `antislop active: <mode> (session override).` or `antislop active: <mode> (global preference).` once before presenting findings or making edits, using the actual mode and source. Acknowledging the user's request without naming the source does not replace this notice. For a task with no UI, copy, interface, or comment surface, do not load or apply antislop and do not ask the mode question.
Only an explicit choice of antislop during or after selects a session mode. A request to review, audit, or avoid file edits does not select a mode; read the global preference in that case. Another skill's mode does not select antislop's mode.
If the mode is unresolved, ask during/after and end the response; wait for the answer before any UI review, planning, or concept. For read-only tasks, put the active-mode notice only at the start of the final answer, never in progress messages. For editing tasks, announce before the first edit and omit it from the final answer.
To update antislop later: `npx antislop-ai --update`, or run `npx antislop-ai` and pick Overwrite them.
<!-- antislop:end -->
