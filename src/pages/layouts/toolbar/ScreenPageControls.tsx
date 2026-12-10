import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Button, Input, Popconfirm, Select, Space } from 'antd';
import {
  ArrowDown,
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Plus,
  Trash2,
} from 'lucide-react';

import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useBindingsStore } from '@features/hotkey-bindings/bindings-context';
import { BindingSummaryRow } from '@features/hotkey-bindings/BindingSummaryRow';
import { screenPageActionId } from '@features/hotkey-bindings/screen-page-actions';
import { Card, PanelWidgetProvider } from '@features/widget-settings/Card';
import { SettingRow } from '@features/widget-settings/SettingRow';
import type { LayoutMonitor } from '@shared/contracts/widget-settings';
import { screenPages, startingScreenPage } from '@shared/lib/screen-pages';
import { ToolbarButton } from '@shared/ui/Toolbar/ToolbarButton';

import { BackgroundControls } from './BackgroundControls';
import styles from './ScreenPageControls.module.scss';

const PAGE_ACTION_ICON_SIZE = 14;

const usePageOptions = (monitor: LayoutMonitor | undefined) => {
  const { t } = useTranslation('main-app');

  return monitor
    ? screenPages(monitor).map((page, index) => ({
        value: page.id,
        label:
          page.name ||
          t('layoutEditor.screenPages.number', { number: index + 1 }),
      }))
    : [];
};

export const ScreenPageControls = observer(
  ({ monitorName }: { monitorName: string }) => {
    const layouts = useLayoutsStore();
    const { t } = useTranslation('main-app');
    const layout = layouts.editingLayout;
    const monitor = layouts.monitorByName(monitorName);
    const options = usePageOptions(monitor);

    if (!layout || !monitor) {
      return null;
    }

    return (
      <div className={styles.navigation}>
        <ToolbarButton
          icon={ChevronLeft}
          title={t('layoutEditor.screenPages.previous')}
          isDisabled={options.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, -1)}
        />
        <Select
          size="small"
          className={styles.navigationSelect}
          aria-label={t('layoutEditor.screenPages.active')}
          value={layouts.screenPageId(layout, monitor)}
          options={options}
          popupMatchSelectWidth={false}
          onChange={(pageId) =>
            layouts.selectScreenPage(layout, monitor, pageId)
          }
        />
        <ToolbarButton
          icon={ChevronRight}
          title={t('layoutEditor.screenPages.next')}
          isDisabled={options.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, 1)}
        />
        <ToolbarButton
          icon={Plus}
          title={t('layoutEditor.screenPages.add')}
          onClick={() => layouts.addScreenPage(layout, monitor)}
        />
      </div>
    );
  }
);

export const ScreenPageSettings = observer(
  ({ monitorName }: { monitorName: string }) => {
    const layouts = useLayoutsStore();
    const bindings = useBindingsStore();
    const { t } = useTranslation('main-app');
    const layout = layouts.editingLayout;
    const monitor = layouts.monitorByName(monitorName);
    const options = usePageOptions(monitor);

    if (!layout || !monitor) {
      return null;
    }

    const pages = screenPages(monitor);
    const activeId = layouts.screenPageId(layout, monitor);
    const activeIndex = pages.findIndex((page) => page.id === activeId);
    const activeName = pages[activeIndex]?.name ?? '';
    const actions = [
      screenPageActionId('previous', layout.id, monitor.name),
      screenPageActionId('next', layout.id, monitor.name),
      screenPageActionId('show', layout.id, monitor.name, activeId),
      screenPageActionId('hold', layout.id, monitor.name, activeId),
    ];

    return (
      <div className={styles.settings}>
        <PanelWidgetProvider widgetId="layout-editor-screen">
          <Card title={t('layoutEditor.screenPages.settings')} defaultOpen>
            <SettingRow stacked title={t('layoutEditor.screenPages.active')}>
              <ScreenPageControls monitorName={monitorName} />
            </SettingRow>
            <SettingRow stacked title={t('layoutEditor.screenPages.name')}>
              <Input
                size="small"
                key={JSON.stringify([
                  layout.id,
                  monitor.name,
                  activeId,
                  activeName,
                ])}
                aria-label={t('layoutEditor.screenPages.name')}
                placeholder={options[activeIndex]?.label}
                defaultValue={activeName}
                onBlur={(event) => {
                  if (event.target.value.trim() !== activeName) {
                    layouts.renameScreenPage(
                      monitor,
                      activeId,
                      event.target.value
                    );
                  }
                }}
                onPressEnter={(event) => event.currentTarget.blur()}
              />
            </SettingRow>
            <SettingRow stacked title={t('layoutEditor.screenPages.starting')}>
              <Select
                size="small"
                className={styles.settingsSelect}
                aria-label={t('layoutEditor.screenPages.starting')}
                value={startingScreenPage(monitor)}
                options={options}
                onChange={(pageId) =>
                  layouts.setStartingScreenPage(monitor, pageId)
                }
              />
            </SettingRow>
            {pages.length > 1 && (
              <Space wrap>
                <Button
                  size="small"
                  title={t('layoutEditor.screenPages.moveEarlier')}
                  aria-label={t('layoutEditor.screenPages.moveEarlier')}
                  icon={<ArrowUp size={PAGE_ACTION_ICON_SIZE} />}
                  disabled={activeIndex === 0}
                  onClick={() => layouts.moveScreenPage(monitor, activeId, -1)}
                />
                <Button
                  size="small"
                  title={t('layoutEditor.screenPages.moveLater')}
                  aria-label={t('layoutEditor.screenPages.moveLater')}
                  icon={<ArrowDown size={PAGE_ACTION_ICON_SIZE} />}
                  disabled={activeIndex === pages.length - 1}
                  onClick={() => layouts.moveScreenPage(monitor, activeId, 1)}
                />
                <Popconfirm
                  title={t('layoutEditor.screenPages.deleteConfirm')}
                  onConfirm={() =>
                    layouts.deleteScreenPage(layout, monitor, activeId)
                  }
                >
                  <Button
                    size="small"
                    danger
                    icon={<Trash2 size={PAGE_ACTION_ICON_SIZE} />}
                  >
                    {t('layoutEditor.screenPages.delete')}
                  </Button>
                </Popconfirm>
              </Space>
            )}
          </Card>

          <Card title={t('widgetSettings.groups.background')}>
            <BackgroundControls
              monitorName={monitorName}
              onPicked={() => undefined}
            />
          </Card>

          {pages.length > 1 && (
            <Card title={t('widgetSettings.groups.hotkeys')} defaultOpen>
              {actions.map((actionId) => {
                const action = bindings.actionById(actionId);

                return (
                  action && (
                    <BindingSummaryRow
                      key={actionId}
                      action={action}
                      hideTarget
                    />
                  )
                );
              })}
            </Card>
          )}
        </PanelWidgetProvider>
      </div>
    );
  }
);
