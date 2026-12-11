# Minecraft Vanilla+ Project — `faloonai.aternos.me` (26.3)

Документация, аудит, конфигурации и журналы оптимизации серверной (PaperMC 26.3 на Aternos) и клиентской (Fabric 26.3 / Fabulously Optimized на Freesm Launcher) частей проекта.

## Ключевые параметры проекта
- **Версия Minecraft:** `26.3`
- **Концепция:** Vanilla / Vanilla+ (сохранение ванильных механик, стабильность и производительность без превращения в RPG/техно-сборку)
- **Адрес сервера:** `faloonai.aternos.me` (порт `23422`)
- **Ядро сервера:** PaperMC `26.3-273-main@f9a9898` (Java 25, Eclipse Adoptium Temurin-25.0.5.1+2)
- **Хостинг:** Aternos (4 ГБ диска, `online-mode=false`, `white-list=false`)
- **Клиентский лаунчер:** Freesm Launcher
  - Исходный экземпляр: [26.3 Fabric](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric)
  - Резервная копия конфигов (11.12.2026): [backup_20261211](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric/backup_20261211)
  - Оптимизированный тестовый экземпляр: [26.3 Fabric Optimized Test](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric%20Optimized%20Test)

## Содержание документации
1. [Инфраструктура и оборудование](docs/infrastructure-and-hardware.md) — ограничения Aternos, аппаратные характеристики ПК, установленная Java 25.
2. [Серверная часть (PaperMC, плагины, безопасность, spark)](docs/server-optimization.md) — точные настройки `server.properties`, `paper-global.yml`, `paper-world-defaults.yml`, аудит всех 9 плагинов, `Teak's Tweaks 2.1.5`, результаты `spark` и логов.
3. [Клиентская часть (Fabulously Optimized, LOD, Java, графика)](docs/client-optimization.md) — сравнение экземпляров, обновлённые и добавленные моды, профили графики (`Performance` / `Balanced` / `Quality`), параметры JVM и инструкции по откату.
