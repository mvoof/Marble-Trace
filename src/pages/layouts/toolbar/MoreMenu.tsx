import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Ellipsis, Hash, Plus, RotateCw, Rows3 } from 'lucide-react';

import { useDisplaysStore } from '@entities/layout/displays-context';
import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useLayoutEditorUiStore } from '@features/layout-editor/layout-editor-ui-context';

import { AddRemoteScreenButton } from './AddRemoteScreenButton';
import { BackgroundControls } from './BackgroundControls';
import { GridControls } from './GridControls';
import { ToolbarButton } from '@shared/ui/Toolbar/ToolbarButton';
import {
  ToolbarMenuItem,
  ToolbarMenuSection,
} from '@shared/ui/Toolbar/ToolbarMenuItem';
import { ToolbarPopover } from '@shared/ui/Toolbar/ToolbarPopover';

/**
 * The bar's "…": what is set once and left — the grid, the background — and
 * the screens' housekeeping.
 */
export const MoreMenu = observer(() => {
  const layouts = useLayoutsStore();
  const displays = useDisplaysStore();
  const editorUi = useLayoutEditorUiStore();
  const { t } = useTranslation('main-app');

  const remoteScreens = layouts.editingRemoteScreens;
  const selectedScreen = remoteScreens.find(
    (screen) => screen.name === editorUi.focusedMonitorName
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
          onClick={toggle}
        />
      )}
    >
      {({ close }) => (
        <>
          <GridControls />

          <BackgroundControls onPicked={close} />

          <ToolbarMenuSection title={t('layoutEditor.screens')}>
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
