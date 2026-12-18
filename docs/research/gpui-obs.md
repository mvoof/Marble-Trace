# GPUI в OBS Studio на Windows

**Сначала проверить Browser Source** с [удалённым клиентом](gpui-remote-wasm.md) по HTTP. Так для трансляции можно задать отдельные размеры и частоту кадров, а на втором ПК открыть тот же адрес по LAN. Локальная конфигурация для проверки — OBS 33.0.3, CEF на Chromium 150.0.7871.287. Запуск GPUI в OBS и сохранение прозрачности пока не проверены.

## Что известно

- [Browser Source](https://obsproject.com/kb/browser-source) принимает URL и по умолчанию делает фон страницы прозрачным через CSS. Это не гарантирует прозрачности пикселей внутри canvas. [Pster Live Avatar](https://github.com/J-Pster/pster-live-avatar) документирует реальный сценарий с MediaPipe WASM и Three.js в Browser Source через локальный HTTP. Совместимость конкретной сборки GPUI из этого примера не следует.
- [GPUI 0.3.0](https://github.com/zed-industries/gpui/blob/v0.3.0/crates/gpui_platform_web/src/platform.rs) допускает отказ и WebGPU, и WebGL2. [obs-browser](https://github.com/obsproject/obs-browser/blob/master/browser-app.cpp) при отсутствии общей текстуры и флага enable-gpu может отключить GPU-композицию. По этому флагу нельзя судить о доступности WebGL2. Проверять нужно создание контекста и первый кадр самого виджета в OBS.
- Для отдельного окна GPUI в [Game Capture](https://obsproject.com/kb/game-capture-source) включить Allow Transparency. [По умолчанию OBS отключает смешивание](https://github.com/obsproject/obs-studio/blob/master/plugins/win-capture/game-capture.c). Успех зависит от захвата графической поверхности приложения и наличия в ней альфа-канала. Захват одной игры не проверяет захват окна GPUI.
- В [Window Capture](https://obsproject.com/kb/window-capture-source) явно выбрать Windows Graphics Capture. [Реализация WinRT](https://github.com/obsproject/obs-studio/blob/master/libobs-winrt/winrt-capture.cpp) смешивает кадр с учётом альфа-канала, [BitBlt](https://github.com/obsproject/obs-studio/blob/master/plugins/win-capture/dc-capture.c) использует непрозрачный эффект. Для WinRT ещё нужно убедиться, что Windows передаёт прозрачность окна GPUI.

## Проверка на одной записи телеметрии

Положить источник поверх шахматного фона, записать пустую область, полупрозрачную панель и края текста. Сравнить три пути при одинаковом размере и 60 кадрах/с. Проверить чёрную заливку, ореолы, пропуски кадров OBS и влияние на игру по [методике измерений](gpui-validation.md). Для Browser Source повторить с аппаратным ускорением и без него, проверить загрузку WASM, выбранный графический API, смену сцен и восстановление WebSocket. Для обоих способов захвата окна проверить перекрытие и скрытие оверлея. При сбое браузера на том же ПК первым запасным вариантом проверить WinRT. На втором ПК без окна GPUI такой захват недоступен.
