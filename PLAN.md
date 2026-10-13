# kyvty: applock в стиле ios (android)

## context
хочу блокировку любого приложения паролем/биометрией, как на айфоне: стильно, без колхоза. репа `ryvty/kyvty` пустая (readme + license), делаем с нуля. цель сейчас: mvp для себя (apk на s23 ultra), потом шлифовка и возможно публикация.

## решения (из опроса)
| тема | решение |
|---|---|
| детект запуска | `AccessibilityService`, событие `TYPE_WINDOW_STATE_CHANGED` |
| экран лока | отдельная `Activity` поверх, translucent, стекло + блюр |
| разблок | биометрия + pin (4-6 цифр) |
| таймаут | настраивается по каждому приложению |
| брутфорс | экспоненциальная задержка + фото вора фронталкой + «фейк-картинка» (своя, на выбор) |
| забыл pin | `DEVICE_CREDENTIAL` телефона через `BiometricPrompt`, без сервера |
| антивзлом | device admin (запрет удаления без отключения админа) |
| minSdk | 31 (android 12): нативный блюр, s23 ultra сейчас на 14-16, так что с запасом. target = последний |
| хранение | Room (настройки, список приложений) + Android Keystore (ключ), pin только как соль+хэш |
| доп. фичи | не нужны в mvp (v2: скрытие уведомлений, автолок по wifi, группы) |
| релиз | mvp apk для себя |

## стек
kotlin, jetpack compose (material3 + кастом), room, hilt (или ручной di, по минимализму: ручной), coroutines/flow, `androidx.biometric`, CameraX (фото вора), gradle kts + version catalog.

## архитектура
```
app/
  data/       Room: ProtectedApp(pkg, enabled, relockPolicy, lastUnlockAt), Settings; PinStore (PBKDF2 + Keystore-wrapped salt)
  service/    LockAccessibilityService  <- ядро
              AdminReceiver             <- device admin
  lock/       LockActivity (translucent), LockViewModel, LockState
  ui/         Compose: onboarding, список приложений, настройки, тема, компоненты (PinPad, Dots, AppIcon)
  intruder/   IntruderCapture (CameraX front), IntruderLog
```

### поток лока
1. сервис ловит `WINDOW_STATE_CHANGED` -> `packageName`
2. если пакета нет в защищённых, это наш `LockActivity` или launcher/systemui -> игнор
3. если пакет защищён и `now - lastUnlockAt > relockTimeout` (или приложение выходило из foreground) -> `startActivity(LockActivity, NEW_TASK, extra=pkg)`
4. `LockActivity` показывает иконку/название приложения + pin-пад, сразу триггерит `BiometricPrompt`
5. успех -> `lastUnlockAt = now`, `finish()`, под ним уже открыто нужное приложение
6. отказ/назад -> `GLOBAL_ACTION_HOME`, чтоб не было доступа к приложению
7. N неверных pin -> задержка (30с, 5м, 30м...) + снимок фронталкой + показ фейк-картинки

### дизайн лока (чтоб не колхоз)
- блюр: `Window.setBackgroundBlurRadius()` + `windowIsTranslucent`, проверка `windowManager.isCrossWindowBlurEnabled`, fallback: тёмный scrim 85%
- крупная иконка приложения сверху, 4-6 точек pin, цифровая клавиатура 3x4 как на ios (круглые полупрозрачные кнопки, haptic на нажатие, shake при ошибке)
- анимации: spring для появления, fade для закрытия; шрифт системный, без лишних цветов
- 3 темы: тёмное стекло, светлое стекло, amoled

### самозащита
- device admin: удалить приложение нельзя, пока админ не отключён
- сервис охраняет экраны настроек (`com.android.settings`, `packageinstaller`) с упоминанием нашего приложения -> требуем pin
- `FLAG_SECURE` на `LockActivity` и скрытие превью в recents
- честно: от `adb`/safe mode/безопасного режима не защищает, это ок для mvp

## шаги реализации
1. каркас: gradle, hilt-less di, тема, навигация, пустые экраны
2. хранилище: Room + `PinStore` (PBKDF2, 210k итераций, соль в Keystore), unit-тесты хэша
3. `LockAccessibilityService` + onboarding разрешений (accessibility, overlay, usage, device admin, camera, notifications)
4. `LockActivity` без дизайна: pin + biometric + запрет обхода (`onBackPressed`, task affinity, `excludeFromRecents`)
5. список приложений: поиск, тумблер, per-app таймаут (сразу / 1 мин / 5 мин / до выхода)
6. дизайн: блюр, pin-пад, анимации, haptics, темы
7. антиброт: задержки, `IntruderCapture`, экран «попытки взлома» с фото, фейк-картинка (photo picker)
8. device admin + самозащита настроек
9. оптимизация под samsung: инструкция «не усыплять» (battery -> never sleeping), проверка что сервис не убивается one ui
10. сборка release apk, подпись, установка на s23

## риски и что проверить на девайсе
- запуск activity из сервиса в фоне: у accessibility есть исключение, но для надёжности просим ещё `SYSTEM_ALERT_WINDOW`
- мигание защищённого приложения на долю секунды до лока (главный враг «стильности»): минимизируем задержкой детекта <50мс, можно закрывать ещё и показом overlay-шторки сразу
- one ui убивает фоновые сервисы и ограничивает accessibility: exclude из battery optimization, добавить в «never sleeping apps»
- блюр на one ui может быть выключен (режим энергосбережения): есть fallback
- google play: accessibility требует декларацию и видео, поэтому в mvp только apk
- фронталка из фона: на android 12+ камера из сервиса ограничена, снимаем из `LockActivity` (она на переднем плане)

## verification
- unit: хэш и сравнение pin, экспоненциальные задержки, логика relock timeout
- ручной сценарий на s23 ultra: включить защиту на 3 приложения (мессенджер, галерея, банк) -> открыть каждое: появляется лок без вспышки содержимого -> верный pin / отпечаток открывает -> 3 неверных pin дают задержку и фото
- проверить: назад из лока уходит на home, recents не светит содержимое, перезагрузка телефона -> сервис поднимается, удалить приложение нельзя без отключения админа
- замер: время от открытия приложения до появления лока (цель <100мс)
