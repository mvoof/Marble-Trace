import { lazy, Suspense, useEffect } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Layers, MousePointer2 } from 'lucide-react';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { componentForWidget } from '@widgets/registry';
import { WidgetInstanceScope } from '@widgets/instance-scope/WidgetInstanceScope';
import { WidgetContainer } from '@app/windows/overlay/components/WidgetContainer/WidgetContainer';
import { usePreviewContentStore } from '@app/preview-content-store';
import styles from './OverlayCanvas.module.scss';
import { CoreProvider } from '@app/store-providers';
import { useAppSettingsStore } from '@entities/app-settings/app-settings-context';
import { useBindingsStore } from '@features/hotkey-bindings/bindings-context';
import { useSimStore } from '@entities/sim/sim-context';
import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useLayoutToastStore } from '@entities/layout/layout-toast-context';
import { useLiveWidgetsStore } from '@entities/layout/live-widgets-context';
import { useOverlayRoot } from '@app/roots/overlay-root-context';
import { screenPages } from '@shared/lib/screen-pages';

// The editing controls and widget picker stay out of the initial bundle.
const DragModeBar = lazy(() =>
  import('@app/windows/overlay/components/DragModeBar/DragModeBar').then(
    (module) => ({ default: module.DragModeBar })
  )
);

export const OverlayCanvas = observer(() => {
  const appSettings = useAppSettingsStore();
  const { settingsClient } = useOverlayRoot();
  const liveWidgets = useLiveWidgetsStore();
  const layoutToast = useLayoutToastStore();
  const layouts = useLayoutsStore();
  const bindings = useBindingsStore();
  const simStore = useSimStore();
  const { t } = useTranslation('main-app');

  // Both modes hand the mouse to the overlay; drag mode also unlocks widget moving.
  const mouseEnabled = appSettings.dragMode || appSettings.interactMode;

  useEffect(() => {
    getCurrentWebviewWindow()
      .setIgnoreCursorEvents(!mouseEnabled)
      .catch((err: unknown) => console.error(err));
  }, [mouseEnabled]);

  const { dragMode } = appSettings;
  const { hideAllWidgets, editorGridSize } = appSettings.appSettings;

  // Placing widgets with the game closed, the real stores are empty and every
  // widget draws a fraction of its running self. Sample telemetry stands in for
  // the session so the driver places the widget at the size it will be.
  const previewStore = usePreviewContentStore(
    dragMode && simStore.status !== 'connected'
  );

  const showInteractBanner = appSettings.interactMode;

  const { interactHotkeyMode } = appSettings.appSettings;

  // A device button has no name worth printing, so the banner falls back to
  // naming the mode alone when interact mode is bound to one.
  const interactKey = bindings.primaryAccelerator('app:toggle-interact-mode');

  const interactBannerText = !interactKey
    ? t('overlayCanvas.interactMode')
    : interactHotkeyMode === 'hold'
      ? t('overlayCanvas.interactModeHold', { key: interactKey })
      : t('overlayCanvas.interactModeToggle', { key: interactKey });

  const ownBounds = liveWidgets.ownMonitorName
    ? layouts.monitorByName(liveWidgets.ownMonitorName)?.bounds
    : undefined;

  const monitorOffset = {
    transform: `translate(${-(ownBounds?.x ?? 0)}px, ${-(ownBounds?.y ?? 0)}px)`,
  };

  const widgetsHidden = hideAllWidgets || simStore.widgetsSuppressed;
  const layout = layouts.editingLayout;
  const ownMonitor = liveWidgets.ownMonitorName
    ? layouts.monitorByName(liveWidgets.ownMonitorName)
    : undefined;
  const isPagingTarget = ownMonitor?.name === layouts.selectedPagingScreen;
  const ownPageIndex =
    layout && ownMonitor
      ? screenPages(ownMonitor).findIndex(
          (page) => page.id === layouts.screenPageId(layout, ownMonitor)
        )
      : -1;
  const showPagingToast =
    !!ownMonitor &&
    ownPageIndex >= 0 &&
    layoutToast.pageId === screenPages(ownMonitor)[ownPageIndex].id;

  if (widgetsHidden && !dragMode && !showPagingToast) {
    return null;
  }

  // The settings file could not be read, so the widget map still holds the
  // shipped defaults. Painting those would look exactly like the user's own
  // layout had been lost; the main window explains what happened instead.
  if (appSettings.settingsLocked) {
    return null;
  }

  return (
    <div
      className={`${styles.canvas} ${dragMode ? styles.dragActive : ''}`}
      style={{ pointerEvents: mouseEnabled ? 'auto' : 'none' }}
    >
      {dragMode && (
        <Suspense fallback={null}>
          <DragModeBar />
        </Suspense>
      )}

      {dragMode && settingsClient.gridVisible && ownBounds && (
        <div
          className={styles.grid}
          aria-hidden="true"
          style={{
            backgroundSize: `${editorGridSize}px ${editorGridSize}px`,
            backgroundPosition: `${-(ownBounds.x % editorGridSize)}px ${-(ownBounds.y % editorGridSize)}px`,
          }}
        />
      )}

      {/* Widget coordinates are virtual-desktop wide, so this window shifts
          them by its own monitor's origin. Only the widgets whose centre lands
          on this monitor are drawn — dragging one over an edge hands it to the
          neighbouring window. */}
      <div
        key={layouts.liveLayoutId}
        className={styles.monitorOrigin}
        style={monitorOffset}
      >
        {!widgetsHidden &&
          liveWidgets.ownMonitorWidgets.map((widget) => {
            const WidgetComponent = componentForWidget(widget.type);

            if (!WidgetComponent) {
              return null;
            }

            return (
              <WidgetInstanceScope
                key={widget.id}
                type={widget.type}
                instanceId={widget.id}
                core={previewStore ?? undefined}
              >
                <WidgetContainer widgetId={widget.id}>
                  {previewStore ? (
                    <CoreProvider core={previewStore}>
                      <WidgetComponent />
                    </CoreProvider>
                  ) : (
                    <WidgetComponent />
                  )}
                </WidgetContainer>
              </WidgetInstanceScope>
            );
          })}
      </div>

      <div className={styles.toastContainer}>
        {showPagingToast && (
          <output className={styles.toast}>
            <Layers size={14} className={styles.toastIcon} />
            <span className={styles.toastText}>
              {isPagingTarget && `${ownMonitor.name} · `}
              {screenPages(ownMonitor)[ownPageIndex].name ||
                t('layoutEditor.screenPages.number', {
                  number: ownPageIndex + 1,
                })}
            </span>
          </output>
        )}
        {!widgetsHidden && !dragMode && showInteractBanner && (
          <div className={`${styles.toast} ${styles.toastInteract}`}>
            <MousePointer2 size={14} className={styles.toastIconInteract} />
            <span className={styles.toastText}>{interactBannerText}</span>
          </div>
        )}

        {!widgetsHidden && !dragMode && layoutToast.message !== null && (
          <div className={styles.toast}>
            <Layers size={14} className={styles.toastIcon} />
            <span className={styles.toastText}>
              {t('overlayCanvas.layoutSwitched', {
                layout: layoutToast.message,
              })}
            </span>
          </div>
        )}
      </div>
    </div>
  );
});
