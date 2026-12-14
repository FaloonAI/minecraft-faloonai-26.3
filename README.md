<div align="center">

# 🎮 FaloonAI Vanilla+ 26.3

**Оптимизированная клиентская сборка Minecraft 26.3 (Fabric) с дальним горизонтом и лёгкими Vanilla+ улучшениями**

[![Minecraft](https://img.shields.io/badge/Minecraft-26.3-62B47A?style=for-the-badge&logo=minecraft&logoColor=white)](https://www.minecraft.net/)
[![Fabric Loader](https://img.shields.io/badge/Fabric_Loader-0.20.1-DBD0B4?style=for-the-badge)](https://fabricmc.net/)
[![Java](https://img.shields.io/badge/Java-25%2B-ED8B00?style=for-the-badge&logo=openjdk&logoColor=white)](https://adoptium.net/)
[![Client Installer CI](https://img.shields.io/github/actions/workflow/status/FaloonAI/minecraft-faloonai-26.3/installer.yml?branch=main&style=for-the-badge&label=CI)](https://github.com/FaloonAI/minecraft-faloonai-26.3/actions/workflows/installer.yml)
[![Latest Release](https://img.shields.io/github/v/release/FaloonAI/minecraft-faloonai-26.3?style=for-the-badge&label=Release&color=blue)](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest)

</div>

---

## ✨ Что внутри сборки

| Категория | Компоненты | Зачем это нужно |
|---|---|---|
| ⚡ **Производительность** | `Fabulously Optimized` (`Sodium`, `Iris`, `Lithium`, `EntityCulling`, `MoreCulling`, `BadOptimizations`) | Высокий FPS, поддержка шейдеров и минимальные фризы |
| 🏔️ **Дальний горизонт** | `Distant Horizons 3.4.1` + `Chunksmith 5.1.0` | LOD-отрисовка далеко за пределами дальности прогрузки сервера |
| 🧩 **Vanilla+ QoL** | `AppleSkin`, `Jade`, `Mouse Tweaks`, `ShulkerBoxTooltip`, `Better Statistics Screen`, `Chat Heads`, `Not Enough Animations`, `Sound Physics Remastered`, `BetterF3` | Удобный инвентарь, статистика, чат, подсказки, анимации, объёмный звук и читаемый `F3` |
| 🎨 **Визуал и шейдеры** | `Default Dark Mode`, `Fresh Animations`, `MakeUp – Ultra Fast 9.6b` *(пресет под RX 580, выкл. по умолчанию)*, `Mellow 3.5.1`, `Complementary Reimagined` | Тёмный интерфейс, живые анимации мобов и лёгкие шейдеры на выбор |
| 🧠 **Память и JVM** | `4096–6144 МБ`, `G1GC` по умолчанию (`-GcMode ZGC` опционально, Java 25+) | Стабильная работа и плавный frametime без вылетов `jvm.dll` |

---

## 🚀 Быстрая установка и обновление

### Способ 1 — автономный `.exe`-установщик (рекомендуется)
1. Скачайте актуальный установщик из **[GitHub Releases](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest)**:
   - **`faloonai-installer.exe`** — для **Windows 10 / 11** (современный графический интерфейс и CLI).
   - **`faloonai-installer-legacy.exe`** — для **Windows 7 / 8 / 8.1** (лёгкий Win32 GUI и CLI).
2. Запустите файл и нажмите **«Установить сборку»** (или **«Проверить обновления»**).

> [!TIP]
> Установщик работает полностью автономно:
> - **Поддержка 7 лаунчеров:** **Freesm Launcher**, **Prism Launcher**, **Modrinth App**, **CurseForge App**, **TLauncher**, **Legacy Launcher** и стандартный `.minecraft`. Если ни один лаунчер не найден, автоматически устанавливается **Freesm Launcher** (Portable-версия).
> - **Профили под железо:** автоматически определяет ОЗУ, CPU и GPU и выбирает профиль **`Potato`**, **`Low`**, **`Balanced`** или **`High`** (включая переключение тяжёлых модов вроде Distant Horizons / шейдеров).
> - **Оптимизация Windows:** при включённых опциях назначает дискретную GPU для `javaw.exe` и активирует Игровой режим Windows (Game Mode).
> - **Каналы обновлений:** поддержка веток **`Stable`** (основные релизы) и **`Beta`** (тестовые пререлизы) прямо из интерфейса установщика.

<details>
<summary><b>⚙️ CLI-параметры автономного установщика (<code>faloonai-installer.exe</code>)</b></summary>

```powershell
# Проверка индекса и конфигурации без установки и скачивания модов
.\faloonai-installer.exe --dry-run

# Полностью автоматическая установка в консоли (headless)
.\faloonai-installer.exe --headless --launcher freesm --profile auto --channel stable --preserve-options
```

- `--headless` — запуск в консольном режиме без GUI.
- `--dry-run` — проверка `.mrpack` и `modrinth.index.json` без скачивания файлов.
- `--launcher <auto|freesm|prism|modrinth|curseforge|tlauncher|legacy|minecraft>` — выбор целевого лаунчера.
- `--profile <auto|potato|low|balanced|high>` — принудительный выбор профиля производительности.
- `--channel <stable|beta>` — канал обновлений.
- `--check-update` — проверить наличие новой версии сборки/установщика.
- `--preserve-options` — сохранить существующий `options.txt`.
- `--no-system-opt` — пропустить системные оптимизации Windows.

</details>

### Способ 2 — PowerShell-скрипт (legacy / без `.exe`)
1. Скачайте **[`install-client.bat`](https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.bat)** и запустите двойным кликом, либо выполните в PowerShell:
```powershell
$source = Invoke-RestMethod 'https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1'
& ([scriptblock]::Create($source.TrimStart([char]0xFEFF)))
```

### Способ 3 — ручной импорт `.mrpack`
Скачайте [`FaloonAI-VanillaPlus-26.3.mrpack`](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest) и импортируйте архив в **Freesm Launcher**, **Prism Launcher** или **Modrinth App**.

---

## 🔄 Безопасное обновление

При повторном запуске установщика ваши данные не теряются:
- 📁 **Переносятся автоматически:** `saves/` (миры), `screenshots/`, `xaero/` (карты и метки), `Distant_Horizons_server_data/` (LOD-кэш) и `servers.dat`.
- ⚙️ **Личные настройки (`options.txt`):** в интерактивном режиме установщик спросит, сохранить ли ваши клавиши, звук и графику *(по умолчанию — **Да**)*.
- 🛡️ **Откат:** полный снимок предыдущего экземпляра сохраняется в подпапке `.faloonai` внутри каталога экземпляров (хранятся последние **3 копии**).

<details>
<summary><b>⚙️ Продвинутые параметры CLI PowerShell-установщика (<code>install-client.ps1</code>)</b></summary>

```powershell
# Проверка архива и индекса без установки и скачивания модов
.\scripts\install-client.ps1 -DryRun

# Установка с нестандартными путями, проверкой Java и запуском игры
.\scripts\install-client.ps1 `
  -LauncherPath 'D:\Freesm Portable\FreesmLauncher.exe' `
  -LauncherDataDir 'D:\Freesm Data' `
  -JavaPath 'D:\Java\jdk-25\bin\java.exe' `
  -PreserveOptions `
  -Launch
```

- `-Launcher` — целевой лаунчер: `Auto` (по умолчанию), `Freesm`, `TLauncher`, `Legacy` или `Minecraft`.
- `-MinecraftDir` — путь к папке `.minecraft` (для `TLauncher` / `Legacy` / `Minecraft`).
- `-LauncherPath` — путь к `FreesmLauncher.exe` (для portable-версии учитываются `UserData` и `portable.txt`).
- `-LauncherDataDir` — каталог данных лаунчера (передаётся как `--dir`; также поддерживается `FREESMLAUNCHER_DATA_DIR`).
- `-JavaPath` — явный путь к `java.exe` (проверяется Java 25+).
- `-GcMode` — режим сборщика мусора: `G1GC` (по умолчанию, максимальная стабильность), `ZGC` (`-XX:+UseZGC -XX:+AlwaysPreTouch`) или `Default` (без переопределения флагов).
- `-JvmArgs` — произвольные аргументы JVM одной строкой (переопределяют `-GcMode`).
- `-PreserveOptions` — принудительно сохранить `options.txt` без интерактивного вопроса.
- `-HardwareProfile` — профиль железа: `Auto`, `Potato`, `Low`, `Balanced` или `High`.
- `-Launch` — сразу запустить игру после установки.
- `-DryRun` — проверить `.mrpack` и `modrinth.index.json` без скачивания файлов.

</details>

### 🐧 Установка на Linux (Freesm / Prism / TLauncher / Legacy)

```bash
curl -fsSL https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.sh | bash
```

Для установки в конкретный лаунчер или папку `.minecraft`:
```bash
curl -fsSL https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.sh | bash -s -- --launcher tlauncher --minecraft-dir ~/.minecraft
```

### 📦 Ручная установка (TLauncher / Legacy Launcher / любой лаунчер)

В каждом релизе доступен универсальный архив `FaloonAI-VanillaPlus-26.3-universal.zip` (содержит готовые `mods/`, `config/`, `resourcepacks/`, `shaderpacks/`). Распакуйте его в папку `.minecraft` и выберите профиль **Fabric Loader 0.20.1 (Minecraft 26.3)**.

---

## 🛠️ Для разработчика: система обновлений и релизы

Все базовые параметры пака вынесены в [`pack.json`](pack.json) (`instanceName`, `sourceInstancePath`, `lwjglVersion`, `excludeMods`, `excludeConfigDirs`).

```mermaid
flowchart LR
    A["1. Обновить эталонный экземпляр<br/>или код установщика"] --> B["2. Запустить scripts/release.bat<br/>и выбрать Stable или Beta"]
    B --> C["3. Автопроверки: .mrpack,<br/>PowerShell и Rust тесты, тег vX.Y.Z"]
    C --> D["4. GitHub Actions (release.yml)<br/>публикует 4 файла в Releases"]
    D --> E["5. Пользователи получают обновление<br/>в .exe на канале Stable / Beta"]
```

### Как выпустить обновление сборки
1. Обновите моды, конфиги или ресурс-паки в эталонном экземпляре Freesm Launcher (путь задаётся в `pack.json`).
2. Запустите **[`scripts/release.bat`](scripts/release.bat)** двойным кликом (или `.\scripts\release.ps1` / `.\scripts\release.ps1 -Beta` в PowerShell).
3. Выберите канал:
   - **`Stable`** — создаёт тег вида `v1.2.0` (обычный релиз для всех игроков).
   - **`Beta`** — создаёт тег вида `v1.2.0-beta.1` (пререлиз только для тех, кто переключил канал на `Beta` в установщике).
4. Скрипт сам соберёт `dist/FaloonAI-VanillaPlus-26.3.mrpack`, проверит `-DryRun`, прогонит тесты PowerShell и Rust (`cargo test --workspace`), закоммитит архив, создаст тег и отправит всё на GitHub.
5. GitHub Actions ([`release.yml`](.github/workflows/release.yml)) автоматически соберёт и прикрепит к релизу все 4 файла:
   - `faloonai-installer.exe` (Windows 10/11)
   - `faloonai-installer-legacy.exe` (Windows 7/8/8.1)
   - `FaloonAI-VanillaPlus-26.3-universal.zip`
   - `FaloonAI-VanillaPlus-26.3.mrpack`

### Как работает обновление у пользователя
- При нажатии **«Проверить обновления»** в `.exe`-установщике он обращается к GitHub Releases API: на канале `Stable` берёт последний обычный релиз, на канале `Beta` — последний релиз с учётом пререлизов (`-beta`).
- Установленная версия сборки хранится локально в папке экземпляра/игры, поэтому при выходе нового тега `v*` установщик скачивает новый `.mrpack` и обновляет моды и конфиги с сохранением миров и настроек.

<details>
<summary><b>🧪 Локальный запуск автотестов и CI</b></summary>

GitHub Actions ([`installer.yml`](.github/workflows/installer.yml)) проверяет код на `main` и PR, а [`release.yml`](.github/workflows/release.yml) запускается при пуше тега `v*`:

```powershell
# Тесты PowerShell-установщика
.\tests\install-client.Tests.ps1

# Тесты и релизная сборка Rust-установщиков
cd installer
cargo test --workspace
cargo build --release --workspace
```

Если `JAVA_HOME` не задан, `install-client.Tests.ps1` автоматически ищет `java.exe` в Freesm Launcher и `PATH` (при необходимости путь можно передать через `-JavaExe`).

</details>
