# Серверная оптимизация, плагины и безопасность (PaperMC 26.3)

## 1. Baseline-диагностика (`spark` и логи до оптимизации)
- **Логи:** [mclo.gs/Hwn9sX1](https://mclo.gs/Hwn9sX1), [mclo.gs/nbFp3bZ](https://mclo.gs/nbFp3bZ)
- **Spark Health Report:** [spark.lucko.me/JCKH1n9pFl](https://spark.lucko.me/JCKH1n9pFl)
- **Ключевые метрики (1 игрок онлайн — `Faloon`):**
  - **TPS:** `20.0` (1m), `19.98` (5m), `19.99` (15m).
  - **MSPT:** за 1 мин: min `2.11 ms`, median `2.73 ms`, mean `2.89 ms`, p95 `3.69 ms`, max `46.74 ms`; за 5 мин: max `460.31 ms` (одиночный скачок при входе/старте).
  - **Память / GC:** Heap used `~657 MB` / `2300 MB` max; `G1 Young` 4 сборки (`avgTime 45.25 ms`), `G1 Concurrent GC` 4 сборки (`9.75 ms`), `G1 Old Generation` = `0`.
  - **Пинг (`Faloon`):** min `131 ms`, median `159 ms`, mean `151.1 ms`, max/p95 `170 ms` (подключение из `Asia/Novosibirsk` к узлу Aternos).
  - **Сущности (`paper entity list *`):** в `minecraft:overworld` — `142` ticking / `250` non-ticking (`zombie`, `creeper`, `skeleton`, `bat`, `2` жителя); в `the_nether` и `the_end` — `0`.
- **Обнаруженная проблема в исходном логе:** `3 493` строки `Tried to load unrecognized recipe: ResourceKey[minecraft:recipe / teakstweaks:...] removed now.` при входе игрока из-за ранее удалённого плагина `Teak's Tweaks` (`world/datapacks/` при этом пуста).

---

## 2. Применённые изменения конфигураций PaperMC 26.3

Все изменения сохранены в панели Aternos (`0` ошибок синтаксиса YAML) и применены после перезапуска сервера.

### `server.properties`
| Параметр | Было | Стало | Эффект и откат |
|---|---|---|---|
| `view-distance` | `10` | `8` | Снижает число отправляемых/загружаемых чанков на игрока (~289 вместо ~441). Дальняя отрисовка компенсируется `Chunksmith + Distant Horizons`. Откат: вернуть `10`. |
| `simulation-distance` | `5` | `5` | Оставлено без изменений (оптимально для 1 worker-потока). |
| `online-mode` | `false` | `false` | Оставлено для доступа нелицензионных клиентов. |
| `white-list` | `false` | `false` | Оставлено без изменений. |
| `spawn-protection` | `0` | `0` | Оставлено без изменений. |

### `config/paper-global.yml`
| Путь параметра | Было | Стало | Эффект и откат |
|---|---|---|---|
| `chunk-loading-basic.player-max-chunk-load-rate` | `100.0` | `40.0` | Сглаживает пики MSPT и дискового I/O при быстром перемещении/полёте на элитрах. Откат: `100.0`. |
| `scoreboards.save-empty-scoreboard-teams` | `true` | `false` | Предотвращает накопление пустых команд scoreboard от плагинов. Откат: `true`. |

### `config/paper-world-defaults.yml`
| Путь параметра | Было | Стало | Эффект и откат |
|---|---|---|---|
| `environment.optimize-explosions` | `false` | `true` | Кэширует поиск сущностей при взрывах без изменения ванильной механики. Откат: `false`. |
| `hopper.cooldown-when-full` | `false` | `true` | Снижает лишние проверки у заполненных воронок (`disable-move-event` оставлен `false` для совместимости с `CoreProtect`/`ChestSort`). Откат: `false`. |
| `misc.redstone-implementation` | `VANILLA` | `VANILLA` | Сохранена 100% ванильная работа редстоуна. |
| `tick-rates.sensor.villager.secondarypoisensor` | `40` | `80` | Уменьшает частоту поиска вторичных POI жителями в 2 раза без заморозки AI. Откат: `40`. |
| `spawning.alt-item-despawn-rate.enabled` | `false` | `true` | Ускоряет деспаун мусорных блоков (`cobblestone: 1200`, `netherrack: 1200`, `dirt: 1200` — 60 сек вместо 5 мин). Откат: `false`. |
| `chunks.entity-per-chunk-save-limit` | `-1` (все) | `arrow: 16`, `snowball: 16`, `ender_pearl: 16`, `experience_orb: 32` | Защищает чанки от перегрузки снарядами/орбами при сохранении и загрузке. Откат: `-1`. |

---

## 3. Установленные серверные плагины (9 шт.)

| Плагин | Исходно | Текущая версия | Статус и примечания |
|---|---|---|---|
| **All-in-One VeinMiner & TreeFeller** | `1.1.8.1` | `1.1.8.1` | Актуален для Paper 26.3. |
| **ChestSort** | `1.3` | `1.3` | Актуален для Paper 26.3 (сортировка сундуков двойным кликом). |
| **Chunksmith** | `4.9.0` | `5.1.0` | Обновлён; синхронизирован с клиентским `chunksmith-5.1.0+26.3.jar`. |
| **GSit** | `3.8.0` | `3.9.0` | Обновлён; поддержка 26.3/26.4. |
| **LuckPerms** | `5.5.93` | `5.5.95` | Обновлён (`LuckPerms-Bukkit-5.5.95.jar`, H2). *Примечание:* версия `5.5.96` Legacy (`LuckPerms-Bukkit-Legacy-5.5.96.jar`) на Paper 26.3 падает с `NoClassDefFoundError` в `BukkitLegacyLoaderPlugin`. |
| **SkinsRestorer** | `15.12.6` | `15.12.7` | Обновлён; UUID и profile API работают (`2/2`). |
| **Teak's Tweaks** | *(удалён ранее)* | `2.1.5` | Возвращён (Paper plugin); `packs`: 29+1 вкл, `crafting-tweaks`: 14 вкл. |
| **AuthMe Reloaded** | — | `6.0.1-b2770` | Установлен для защиты аккаунтов при `online-mode=false` (`Hooked into LuckPerms!`). |
| **CoreProtect Community Edition** | — | `25.0` | Установлен для логирования и отката гриферства (DuckDB). Рекомендуется периодически чистить старые записи (`/co purge t:30d`) из-за лимита 4 ГБ диска. |

### Настройка `Teak's Tweaks 2.1.5` (`plugins/TeaksTweaks/config.yml`)
- Язык: `server-language: 'ru_RU'`, команда `/mechanics` активна.
- Включены `29` базовых `packs` + вручную включён `fast-leaf-decay: enabled: true` (сохранён на диске; так как в 2.1.5 нет подкоманды `reload`, активируется при следующем перезапуске сервера).
- Включены `14` `crafting-tweaks` (`back-to-blocks`, `universal-dyeing`, `dropper-to-dispenser`, `straight-to-shapeless`, `carpet-to-blocks` и др.).
- **Рекомендация:** не включать `stair-chairs` (дублирует `GSit`) и `chunk-loaders` (лишняя нагрузка на Aternos).

---

## 4. Стратегия прегенерации `Chunksmith` на Aternos
С учётом лимита диска **4 ГБ** и 1 worker-потока:
- `world` (Overworld): прегенерация в радиусе **2000–2500 блоков** от спауна (`/cs world world`, `/cs spawn`, `/cs radius 2000`, `/cs start`).
- `world_nether`: радиус **1000–1200 блоков**.
- `world_the_end`: радиус **1500 блоков**.
- Контролировать размер автобэкапа в панели Aternos после каждого этапа.

---

## 5. Команды администрирования и проверки
```text
# Производительность (spark)
spark tps
spark health --memory
spark profiler start --timeout 300
spark profiler start --only-ticks-over 100 --timeout 300

# Сущности и плагины
paper entity list * minecraft:overworld
plugins

# Безопасность и откат (CoreProtect / LuckPerms)
co i
co rollback u:<ник> t:1h r:20
co purge t:30d
lp user <ник> parent set admin
```
