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

## 🚀 Быстрая установка и обновление (Windows / Freesm Launcher)

### Способ 1 — в один клик (рекомендуется)
1. Скачайте **[`install-client.bat`](https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.bat)**.
2. Запустите файл двойным кликом.

> [!TIP]
> Скрипт сам скачает актуальную версию установщика, при необходимости установит **Freesm Launcher**, определит характеристики вашего ПК (ОЗУ и видеокарту) и предложит профиль (`Low`, `Balanced` или `High`), загрузит 62 мода с Modrinth CDN с проверкой `SHA-512` и настроит экземпляр.

### Способ 2 — через PowerShell в одну строку
```powershell
$source = Invoke-RestMethod 'https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1'
& ([scriptblock]::Create($source.TrimStart([char]0xFEFF)))
```

### Способ 3 — ручной импорт `.mrpack`
Скачайте [`FaloonAI-VanillaPlus-26.3.mrpack`](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest) и импортируйте архив в **Freesm Launcher** или **Prism Launcher**.

---

## 🔄 Безопасное обновление

При повторном запуске установщика ваши данные не теряются:
- 📁 **Переносятся автоматически:** `saves/` (миры), `screenshots/`, `xaero/` (карты и метки), `Distant_Horizons_server_data/` (LOD-кэш) и `servers.dat`.
- ⚙️ **Личные настройки (`options.txt`):** в интерактивном режиме установщик спросит, сохранить ли ваши клавиши, звук и графику *(по умолчанию — **Да**)*.
- 🛡️ **Откат:** полный снимок предыдущего экземпляра сохраняется в подпапке `.faloonai` внутри каталога экземпляров (хранятся последние **3 копии**).

<details>
<summary><b>⚙️ Продвинутые параметры CLI и нестандартные пути</b></summary>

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
- `-HardwareProfile` — профиль железа: `Auto`, `Low` (2–4 ГБ RAM, DH 64, Mellow), `Balanced` (4–6 ГБ RAM, DH 128, MakeUp) или `High` (4–8 ГБ RAM, DH 192, Complementary).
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

## 🛠️ Для мейнтейнера (сборка и релизы)

Все базовые параметры пака вынесены в единый конфиг [`pack.json`](pack.json) (`instanceName`, `sourceInstancePath`, `lwjglVersion`, `excludeMods`, `excludeConfigDirs`).

```mermaid
flowchart LR
    A["Обновить эталонный экземпляр<br/>в Freesm Launcher"] --> B["Запустить scripts/release.bat"]
    B --> C["build-mrpack.ps1<br/>+ тесты + тег vX.Y.Z"]
    C --> D["GitHub Actions (release.yml)<br/>публикует .mrpack в Releases"]
```

1. Обновите моды, конфиги или ресурс-паки в эталонном экземпляре Freesm Launcher.
2. Запустите **[`scripts/release.bat`](scripts/release.bat)** двойным кликом (или `.\scripts\release.ps1` в PowerShell).
3. Подтвердите предложенную версию (или введите свою) — скрипт пересоберёт `dist\FaloonAI-VanillaPlus-26.3.mrpack`, проверит `-DryRun`, прогонит автотесты, закоммитит архив, создаст тег и отправит изменения на GitHub.

<details>
<summary><b>🧪 Локальный запуск автотестов и CI</b></summary>

GitHub Actions ([`installer.yml`](.github/workflows/installer.yml)) проверяет установщик на **Windows PowerShell 5.1** и **PowerShell 7** при каждом `push` и `pull_request`:

```powershell
.\tests\install-client.Tests.ps1
```

Если `JAVA_HOME` не задан, тестовый скрипт автоматически ищет `java.exe` в Freesm Launcher и `PATH` (при необходимости путь можно передать через `-JavaExe`).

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

## 📚 Документация проекта

- 🖥️ [Клиентская оптимизация и список модов](docs/client-optimization.md)
- 🌐 [Серверная оптимизация и плагины (PaperMC 26.3)](docs/server-optimization.md)
- 🔧 [Инфраструктура и оборудование](docs/infrastructure-and-hardware.md)
