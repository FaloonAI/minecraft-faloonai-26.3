# FaloonAI Vanilla+ 26.3 (Client Modpack)

Оптимизированная клиентская сборка Minecraft **26.3** на базе **Fabric Loader 0.20.1** и **Fabulously Optimized** с поддержкой LOD (`Distant Horizons` + `Chunksmith`) и лёгкими Vanilla+ улучшениями.

## Быстрая установка (Windows / Freesm Launcher)

Выполните в PowerShell:
```powershell
$source = Invoke-RestMethod 'https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1'
& ([scriptblock]::Create($source.TrimStart([char]0xFEFF)))
```

Или скачайте оба файла из `scripts` (`install-client.bat` и `install-client.ps1`) в одну папку и запустите `install-client.bat` — скрипт автоматически:
1. Проверит наличие **Freesm Launcher** (и при необходимости скачает актуальный установщик с GitHub).
2. Скачает последний релиз `.mrpack` (`FaloonAI-VanillaPlus-26.3.mrpack`).
3. Загрузит 59 модов с Modrinth CDN с проверкой контрольных сумм `SHA-512`.
4. Установит конфигурации, ресурс-паки, шейдерпак и настроит память и JVM-аргументы (`4096–6144 МБ`, `-XX:+UseZGC -XX:+AlwaysPreTouch`).

При повторной установке миры (`saves/`), скриншоты (`screenshots/`), карты (`xaero/`), LOD-кэш (`Distant_Horizons_server_data/`) и `servers.dat` автоматически переносятся в новый экземпляр. Чтобы также сохранить личный `options.txt` (раскладку клавиш, звук и т.д.), добавьте флаг `-PreserveOptions`. Полный снимок предыдущего экземпляра сохраняется в подпапке `.faloonai` внутри каталога экземпляров (хранятся последние 3 копии).

Чтобы проверить архив и индекс без установки и скачивания модов, добавьте `-DryRun` в конец последней строки команды или запустите `.\install-client.ps1 -DryRun`.

### Нестандартные пути Freesm и запуск игры

```powershell
.\install-client.ps1 -LauncherPath 'D:\Freesm Portable\FreesmLauncher.exe' -LauncherDataDir 'D:\Freesm Data' -Launch -JavaPath 'D:\Java\jdk-25\bin\java.exe'
```

- `-LauncherPath` задаёт путь к FreesmLauncher.exe. Для portable-версии скрипт ищет рядом с ним `UserData` или `portable.txt`.
- `-LauncherDataDir` задаёт каталог данных лаунчера и передаётся Freesm как `--dir` при запуске. Без параметра скрипт учитывает `FREESMLAUNCHER_DATA_DIR`, portable-версию и обычный каталог `%APPDATA%\FreesmLauncher`. Каталог экземпляров берётся из `InstanceDir` в `freesmlauncher.cfg`, по умолчанию это `instances` внутри каталога данных.
- `-Launch` требует Java 25 или новее с рабочим ZGC. Скрипт проверяет Java из настроек Freesm, его каталога `java`, `JAVA_HOME` и `PATH`, затем закрепляет рабочий путь в новом экземпляре. `-JavaPath` позволяет указать конкретный `java.exe` и проверяет его также при установке без `-Launch`.

GitHub Actions запускает проверки установщика на Windows PowerShell 5.1 и PowerShell 7 при push и pull request. Для локального запуска укажи путь к Java 25:

```powershell
.\tests\install-client.Tests.ps1 -JavaExe 'D:\Java\jdk-25\bin\java.exe'
```

## Ручная установка

Скачайте `FaloonAI-VanillaPlus-26.3.mrpack` из раздела [Releases](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest) и импортируйте файл в Freesm Launcher / Prism Launcher.

## Обновление сборки и публикация релиза (для мейнтейнера)

После обновления модов, конфигов или ресурс-паков в эталонном экземпляре Freesm Launcher выполните одну команду:

```powershell
.\scripts\release.ps1 -PackVersion 1.1.0
```

Скрипт пересоберёт `dist\FaloonAI-VanillaPlus-26.3.mrpack` через [build-mrpack.ps1](scripts/build-mrpack.ps1), прогонит `-DryRun` и автотесты, закоммитит архив, создаст тег `v1.1.0` и отправит его на GitHub, где workflow [release.yml](.github/workflows/release.yml) автоматически создаст GitHub Release.
