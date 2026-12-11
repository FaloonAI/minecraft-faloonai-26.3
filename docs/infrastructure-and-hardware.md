# Инфраструктура и оборудование

## 1. Серверная инфраструктура (Aternos)
- **Панель управления:** `https://aternos.org/` (сервер `faloonai`)
- **ОС и JVM на сервере:** `Linux 6.12.121+deb13-amd64` (amd64), `Eclipse Adoptium Temurin-25.0.5.1+2` (Java 25 LTS)
- **Ядро:** `Paper 26.3-273-main@f9a9898` (`26.3.build.273-stable`)
- **Наблюдаемые ресурсы и ограничения:**
  - **RAM:** по отчёту `spark` (`JCKH1n9pFl`) Heap max = `2.25 ГБ` (`2411724800` байт), Non-Heap max = `920 MB`; в панели Aternos после добавления плагинов отображается `2650 MB RAM`.
  - **Потоки:** `Using 4 threads for Netty based IO`, `[MoonriseCommon] Paper is using 1 worker threads, 1 I/O threads` (лимит CPU-потоков на чанки).
  - **Диск:** жёсткий лимит Aternos **4 ГБ** на весь сервер (последний автобэкап от `11.12.2026, 19:55:42` занимает `153.54 MB`, более ранние — `190.06 MB` и `305.76 MB`).
  - **Сеть и порты:** выделяется один основной порт (и 1 UDP-порт).
    - **BlueMap / Dynmap** на Aternos не поддерживаются (для веб-карты поддерживается только `SquareMap`).
    - **Plasmo Voice** работает на основном UDP-порту по умолчанию; **Simple Voice Chat** требует `port=-1` в `plugins/voicechat/voicechat-server.properties`. Нельзя использовать два UDP-плагина одновременно.
  - **JVM-флаги:** редактирование аргументов запуска Java на Aternos недоступно.

---

## 2. Локальное оборудование клиента
Данные собраны напрямую с рабочей станции Windows:
- **ОС:** Microsoft Windows 11 Pro (`10.0.26200`, 64-bit)
- **CPU:** AMD Ryzen 5 3600X (6 физических ядер / 12 логических потоков, базовая частота `3801 MHz`)
- **RAM:** `31.91 ГБ`
- **GPU:** Radeon RX 580 Series, `8 ГБ` VRAM (`HardwareInformation.qwMemorySize = 8589934592`), драйвер `31.0.21927.6001` (`OpenGL 3.3.0 Core Profile Context 26.12.1.261116`)
  - *Примечание:* в `latest.log` клиента Sodium применяет обходное решение `[AMD_GAME_OPTIMIZATION_BROKEN]` из-за текущей версии драйвера AMD.
- **Монитор:** `1920×1080 @ 165 Гц`
- **Накопители:** Netac NVMe SSD 250GB, Netac NVMe SSD 512GB, TOSHIBA HDWD105 500GB HDD (SATA)
- **Схема питания Windows:** `AMD Ryzen™ Balanced` (`9897998c-92de-4669-853f-b7cd3ecb2790`)
- **Java для клиента:** [java.exe](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/java/java-runtime-epsilon/bin/java.exe) — `OpenJDK 25.0.1+8-LTS` (Microsoft-12574223)
