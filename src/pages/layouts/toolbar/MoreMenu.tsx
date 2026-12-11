import { useState } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Ellipsis, Hash, Plus, RotateCw, Rows3, Settings } from 'lucide-react';

import { useDisplaysStore } from '@entities/layout/displays-context';
import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useLayoutEditorUiStore } from '@features/layout-editor/layout-editor-ui-context';

import { AddRemoteScreenButton } from './AddRemoteScreenButton';
import { BackgroundControls } from './BackgroundControls';
import { GridControls } from './GridControls';
import { ScreenPageControls } from './ScreenPageControls';
import { ToolbarButton } from '@shared/ui/Toolbar/ToolbarButton';
import {
  ToolbarMenuItem,
  ToolbarMenuSection,
} from '@shared/ui/Toolbar/ToolbarMenuItem';
import { ToolbarPopover } from '@shared/ui/Toolbar/ToolbarPopover';
import styles from './MoreMenu.module.scss';

/**
 * The bar's "…": what is set once and left — the grid, the background — and
 * the screens' housekeeping.
 */
export const MoreMenu = observer(() => {
  const layouts = useLayoutsStore();
  const displays = useDisplaysStore();
  const editorUi = useLayoutEditorUiStore();
  const { t } = useTranslation('main-app');
  const [targetName, setTargetName] = useState('');

  const monitors = layouts.editingLayout?.monitors ?? [];
  const targetMonitor = monitors.find((monitor) => monitor.name === targetName);
  const remoteScreens = layouts.editingRemoteScreens;
  const selectedScreen = remoteScreens.find(
    (screen) => screen.name === targetName
  );
  const selectedSlug = selectedScreen?.slug;

  return (
    <ToolbarPopover
      align="end"
      trigger={({ isOpen, toggle }) => (
        <ToolbarButton
          icon={Ellipsis}
          title={t('layoutEditor.moreTools')}
          isOn={isOpen}
          isExpanded={isOpen}
          onClick={() => {
            if (!isOpen) {
              const focused = monitors.find(
                (monitor) => monitor.name === editorUi.focusedMonitorName
              );
              setTargetName(
                focused?.name ?? (monitors.length === 1 ? monitors[0].name : '')
              );
            }

            toggle();
          }}
        />
      )}
    >
      {({ close }) => (
        <>
          <GridControls />

          <ToolbarMenuSection title={t('layoutEditor.screens')}>
            <select
              className={styles.target}
              aria-label={t('layoutEditor.monitorPlaceholder')}
              disabled={monitors.length === 0}
              value={targetMonitor?.name ?? ''}
              onChange={(event) => setTargetName(event.target.value)}
            >
              <option value="" disabled>
                {t('layoutEditor.monitorPlaceholder')}
              </option>
              {monitors.map((monitor) => (
                <option key={monitor.name} value={monitor.name}>
                  {monitor.name}
                </option>
              ))}
            </select>

            <BackgroundControls
              monitorName={targetMonitor?.name}
              onPicked={close}
            />
            {targetMonitor && (
              <ScreenPageControls monitorName={targetMonitor.name} />
            )}
            {targetMonitor && (
              <ToolbarMenuItem
                icon={Settings}
                label={t('layoutEditor.screenPages.settings', {
                  defaultValue: 'Screen settings',
                })}
                onClick={() => {
                  editorUi.showScreenSettings(targetMonitor.name);
                  close();
                }}
              />
            )}

            {selectedScreen && selectedSlug && (
              <ToolbarMenuItem
                icon={RotateCw}
                label={t('settingsPage.remote.rotateScreen')}
                isDisabled={
                  selectedScreen.bounds.width === selectedScreen.bounds.height
                }
                onClick={() => {
                  const { width, height } = selectedScreen.bounds;

                  layouts.resizeRemoteScreenBySlug(selectedSlug, height, width);
                  close();
                }}
              />
            )}
          </ToolbarMenuSection>

          <ToolbarMenuSection>
            {remoteScreens.length > 0 && (
              <ToolbarMenuItem
                icon={Rows3}
                label={t('layoutEditor.arrangeRemoteScreens')}
                onClick={() => {
                  layouts.arrangeRemoteScreens();
                  close();
                }}
              />
            )}

            <AddRemoteScreenButton
              renderTrigger={(open, isDisabled) => (
                <ToolbarMenuItem
                  icon={Plus}
                  label={t('layoutEditor.addRemoteScreen')}
                  isDisabled={isDisabled}
                  onClick={() => {
                    open();
                    close();
                  }}
                />
              )}
            />

            <ToolbarMenuItem
              icon={Hash}
              label={t('monitorMap.identify')}
              onClick={() => {
                displays.identify();
                close();
              }}
            />
          </ToolbarMenuSection>
        </>
      )}
    </ToolbarPopover>
  );
});
