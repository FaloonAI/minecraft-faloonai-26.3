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

При повторной установке предыдущий экземпляр целиком сохраняется в папке резервной копии в `%APPDATA%\FreesmLauncher`. Миры и личные настройки остаются в этой копии.

Чтобы проверить архив и индекс без установки и скачивания модов, добавьте `-DryRun` в конец последней строки команды или запустите `.\install-client.ps1 -DryRun`.

## Ручная установка

Скачайте `FaloonAI-VanillaPlus-26.3.mrpack` из раздела [Releases](https://github.com/FaloonAI/minecraft-faloonai-26.3/releases/latest) и импортируйте файл в Freesm Launcher / Prism Launcher.
