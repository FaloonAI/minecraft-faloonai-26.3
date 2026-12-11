# Клиентская оптимизация (Freesm Launcher / Fabric 26.3)

## 1. Расположение экземпляра
- **Рабочий экземпляр:** [26.3 Fabric](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric)
  - База: `Fabulously.Optimized-v15.0.0-beta.5` с обновлёнными и добавленными модами (60 модов, включая `Distant Horizons 3.4.1`, `Chunksmith 5.1.0`, `Not Enough Animations`, `Sound Physics Remastered`, `BetterF3`, `AppleSkin`, `Jade`, `Mouse Tweaks`, `ShulkerBoxTooltip`).
- **Резервная копия конфигов (11.12.2026):** [backup_20261211](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric/backup_20261211) (`instance.cfg`, `mmc-pack.json`, `options.txt`, `config/`).

---

## 2. Изменения модов в `26.3 Fabric`

### Обновлённые компоненты (для совместимости с DH 3.4.1 и Sodium 0.9.4)
| Мод | Было (`FO beta.5`) | Стало (`26.3 Fabric`) |
|---|---|---|
| `sodium` | `0.9.2+mc26.3` | `0.9.4+mc26.3` |
| `iris` | `1.11.7+mc26.3` | `1.12.3+mc26.3` *(требуется для Distant Horizons 3.4.1)* |
| `sodium-extra` | `0.9.5+mc26.3` | `0.9.7+mc26.3` |
| `reeses-sodium-options` | `2.2.5+mc26.3` | `2.2.9+mc26.3` |
| `moreculling` | `1.9.1` | `1.9.2` |
| `betterblockentities` (`bbe`) | `1.4.0+mc26.3` | `1.4.1+mc26.3` |
| `controlify` | `3.5.3+mc26.3` | `4.1.0+mc26.3` |
| `lithium` | `0.26.4-mc26.3` | `0.26.6+mc26.3` |
| `entityculling` | `1.12.2-mc26.3` | `1.12.3-mc26.3` |
| `dynamic-fps` | `3.11.10+minecraft-26.3.0` | `3.11.11+minecraft-26.3.0` |
| `modmenu` | `21.0.1` | `21.0.3` |
| `xaerominimap` | `26.3-26.6.2` | `26.3-26.6.3` |
| `xaeroworldmap` | `26.3-1.47.2` | `26.3-1.47.3` |

### Добавленные моды (все проверены по SHA-512 с Modrinth)
| Мод | Версия | Назначение |
|---|---|---|
| **BadOptimizations** | `3.0.2` (`BadOptimizations-3.0.2-26.1-4.jar`) | Оптимизации вне рендеринга (кэш lightmap, неба, тиков вне кадра). |
| **Distant Horizons** | `3.4.1-26.3` | LOD-отрисовка дальнего горизонта; совместима с Iris и шейдерами. |
| **Chunksmith (Fabric)** | `5.1.0+26.3` | Приём предгенерированных LOD-данных от серверного `Chunksmith 5.1.0`. |
| **AppleSkin** | `3.0.10+mc26.3` | Отображение насыщения и восстановления голода на HUD. |
| **Jade** | `26.3.5+fabric` | Информационная панель блока/сущности при наведении. |
| **Mouse Tweaks** | `26.3-2.31-fabric` | Быстрое перетаскивание и сортировка в инвентаре. |
| **ShulkerBoxTooltip** | `5.4.3+26.3-fabric` | Просмотр содержимого шалкера в инвентаре по Shift. |
| **Not Enough Animations** | `1.12.8-mc26.3` | Реалистичные анимации от третьего лица без влияния на геймплей. |
| **Sound Physics Remastered** | `1.5.5+26.3` | Реверберация и окклюзия звука в пещерах и помещениях. |
| **BetterF3** | `20.0.0-Fabric-26.3` | Настраиваемый и читаемый экран отладки F3. |

### Исключённые кандидаты
- **Voxy (`0.2.21-beta`):** требует OpenGL 4.6 контекста, статус beta, ограниченная совместимость с шейдерами.
- **Bobby (`5.2.16+mc26.3`):** кэширует полные чанки без LOD, выше нагрузка на RX 580 при включении шейдеров.
- **C2ME (`0.4.2-alpha`):** альфа-версия; не ускоряет генерацию чанков на удалённом PaperMC-сервере.
- **Visuality (`0.8.0+26.4`):** помечена для `26.4`, не устанавливалась.

---

## 3. Параметры Java 25 и Freesm Launcher ([instance.cfg](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric/instance.cfg))
Проверены запуском `java.exe` (`OpenJDK 25.0.1+8-LTS`):
- `OverrideMemory=true`
- `MinMemAlloc=4096`
- `MaxMemAlloc=6144` *(оптимально для `FO + Distant Horizons + Complementary Reimagined`; без DH и шейдеров достаточно `4096`)*
- `OverrideJavaArgs=true`
- `JvmArgs=-XX:+UseZGC -XX:+AlwaysPreTouch` *(Generational ZGC в Java 25 минимизирует паузы GC и скачки frametime; `-Xms`/`-Xmx` передаются лаунчером автоматически)*.

---

## 4. Три профиля графики (1920×1080 @ 165 Гц, Radeon RX 580 8 ГБ)

| Параметр (`options.txt` / Iris / DH) | Performance | Balanced *(применён)* | Quality |
|---|---|---|---|
| `renderDistance` | `8` (+ DH) | `10` (+ DH `128`) | `12` (+ DH `128`–`192`) |
| `simulationDistance` | `5` | `6` | `6` |
| `entityDistanceScaling` | `0.75` | `1.0` | `1.25` |
| `mipmapLevels` | `2` | `4` | `4` |
| `biomeBlendRadius` | `1` | `2` | `3` |
| `particles` | `1` (Decreased) | `0` (All) | `0` (All) |
| `maxFps` / `enableVsync` | `170` / `false` | `170` / `false` | `170` / `false` |
| Шейдеры (`ComplementaryReimagined_r5.10.1.zip`) | Выкл | Выкл *(на RX 580 срезают FPS с ~165 до ~80)* | Опционально (`Medium`/`High`) |

### Дополнительные конфиги в `26.3 Fabric`
- [DistantHorizons.toml](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric/minecraft/config/DistantHorizons.toml): `lodChunkRenderDistanceRadius = 128` (снижен с `256` для плавности под 165 Гц), `verticalQuality = "MEDIUM"`, `horizontalQuality = "MEDIUM"`.

## 5. Проверка и откат
- Для проверки перезапустите `26.3 Fabric` в Freesm Launcher, зайдите на `faloonai.aternos.me` и проверьте в `latest.log`, что `Chunksmith` получил ответ от сервера и подгружает LOD в `Distant Horizons`, а также стабильность FPS/frametime без шейдеров.
- Для отката восстановите файлы из [backup_20261211](file:///C:/Users/Faloon/AppData/Roaming/FreesmLauncher/instances/26.3%20Fabric/backup_20261211).
