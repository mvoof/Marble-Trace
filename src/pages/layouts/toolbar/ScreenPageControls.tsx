import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { useState } from 'react';
import { Button, Input, Popconfirm, Select, Space, Switch } from 'antd';
import { runInAction } from 'mobx';
import {
  ArrowDown,
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Files,
  Plus,
  Trash2,
} from 'lucide-react';

import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useBindingsStore } from '@features/hotkey-bindings/bindings-context';
import { BindingSummaryRow } from '@features/hotkey-bindings/BindingSummaryRow';
import {
  SCREEN_PAGE_HOLD_MS,
  screenPageActionId,
} from '@features/hotkey-bindings/screen-page-actions';
import { Card, PanelWidgetProvider } from '@features/widget-settings/Card';
import { SettingRow } from '@features/widget-settings/SettingRow';
import type { LayoutMonitor } from '@shared/contracts/widget-settings';
import { isRemoteMonitor } from '@shared/lib/remote-screen';
import { screenPages, startingScreenPage } from '@shared/lib/screen-pages';
import { ToolbarButton } from '@shared/ui/Toolbar/ToolbarButton';
import {
  ToolbarMenuItem,
  ToolbarMenuList,
} from '@shared/ui/Toolbar/ToolbarMenuItem';
import { ToolbarPopover } from '@shared/ui/Toolbar/ToolbarPopover';

import { BackgroundControls } from './BackgroundControls';
import styles from './ScreenPageControls.module.scss';

const PAGE_ACTION_ICON_SIZE = 14;
const PAGE_SELECT_LIST_HEIGHT = 224;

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
  ({
    monitorName,
    inToolbar = false,
  }: {
    monitorName: string;
    inToolbar?: boolean;
  }) => {
    const layouts = useLayoutsStore();
    const { t } = useTranslation('main-app');
    const layout = layouts.editingLayout;
    const monitor = layouts.monitorByName(monitorName);
    const options = usePageOptions(monitor);
    const [selectOpen, setSelectOpen] = useState(false);

    if (!layout || !monitor) {
      return null;
    }

    const activeId = layouts.screenPageId(layout, monitor);
    const pageTitle = t('layoutEditor.screenPages.active');

    return (
      <div className={styles.navigation}>
        <ToolbarButton
          icon={ChevronLeft}
          title={t('layoutEditor.screenPages.previous')}
          isDisabled={options.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, -1)}
        />
        {inToolbar ? (
          <ToolbarPopover
            trigger={({ isOpen, toggle }) => (
              <ToolbarButton
                icon={Files}
                label={
                  options.find((option) => option.value === activeId)?.label ??
                  pageTitle
                }
                title={pageTitle}
                isSelect
                isExpanded={isOpen}
                onClick={toggle}
              />
            )}
          >
            {({ close }) => (
              <>
                <ToolbarMenuItem
                  icon={Plus}
                  label={t('layoutEditor.screenPages.add')}
                  onClick={() => {
                    layouts.addScreenPage(layout, monitor);
                    close();
                  }}
                />
                <ToolbarMenuList>
                  {options.map((option) => (
                    <ToolbarMenuItem
                      key={option.value}
                      icon={Files}
                      label={option.label}
                      isChecked={option.value === activeId}
                      onClick={() => {
                        layouts.selectScreenPage(layout, monitor, option.value);
                        close();
                      }}
                    />
                  ))}
                </ToolbarMenuList>
              </>
            )}
          </ToolbarPopover>
        ) : (
          <Select
            size="small"
            className={styles.navigationSelect}
            aria-label={pageTitle}
            value={activeId}
            options={options}
            popupMatchSelectWidth={false}
            listHeight={PAGE_SELECT_LIST_HEIGHT}
            open={selectOpen}
            onOpenChange={setSelectOpen}
            popupRender={(list) => (
              <>
                <div className={styles.selectAction}>
                  <Button
                    type="text"
                    size="small"
                    block
                    className={styles.selectActionButton}
                    icon={<Plus size={PAGE_ACTION_ICON_SIZE} />}
                    onMouseDown={(event) => event.preventDefault()}
                    onClick={() => {
                      layouts.addScreenPage(layout, monitor);
                      setSelectOpen(false);
                    }}
                  >
                    {t('layoutEditor.screenPages.add')}
                  </Button>
                </div>
                {list}
              </>
            )}
            onChange={(pageId) =>
              layouts.selectScreenPage(layout, monitor, pageId)
            }
          />
        )}
        <ToolbarButton
          icon={ChevronRight}
          title={t('layoutEditor.screenPages.next')}
          isDisabled={options.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, 1)}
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
    const showActionId = screenPageActionId(
      'show',
      layout.id,
      monitor.name,
      activeId
    );
    const holdActionId = screenPageActionId(
      'hold',
      layout.id,
      monitor.name,
      activeId
    );
    const holdMode =
      pages[activeIndex]?.holdToShow ??
      bindings.bindingsFor(holdActionId).length > 0;
    const holdLabel = t('layoutEditor.screenPages.holdMode', {
      defaultValue: 'Show while held',
    });
    const pageAction = bindings.actionById(
      holdMode ? holdActionId : showActionId
    );
    const globalActions = [
      'previous-screen',
      'next-screen',
      'previous',
      'next',
    ];

    return (
      <div className={styles.settings}>
        <PanelWidgetProvider widgetId="layout-editor-screen">
          <Card title={t('layoutEditor.screenPages.settings')} defaultOpen>
            <SettingRow stacked title={t('layoutEditor.screenPages.active')}>
              <ScreenPageControls monitorName={monitorName} />
              {pageAction && (
                <div className={styles.pageShortcut}>
                  <BindingSummaryRow
                    action={pageAction}
                    label={t('bindings.actions.showPage')}
                  />
                  <SettingRow
                    title={holdLabel}
                    desc={
                      holdMode
                        ? t('layoutEditor.screenPages.holdDelay', {
                            defaultValue:
                              'Hold for {{milliseconds}} ms to show the page until release.',
                            milliseconds: SCREEN_PAGE_HOLD_MS,
                          })
                        : undefined
                    }
                  >
                    <Switch
                      size="small"
                      aria-label={holdLabel}
                      checked={holdMode}
                      onChange={(checked) =>
                        runInAction(() => {
                          bindings.moveActionBindings(
                            checked ? showActionId : holdActionId,
                            checked ? holdActionId : showActionId
                          );
                          layouts.setScreenPageHoldMode(
                            layout,
                            monitor,
                            activeId,
                            checked
                          );
                        })
                      }
                    />
                  </SettingRow>
                </div>
              )}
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
            {isRemoteMonitor(monitor) && (
              <>
                <SettingRow
                  title={t('layoutEditor.screenPages.showPageButtons')}
                >
                  <Switch
                    size="small"
                    aria-label={t('layoutEditor.screenPages.showPageButtons')}
                    checked={monitor.showPageButtons !== false}
                    onChange={(checked) =>
                      layouts.setRemotePageNavigation(
                        monitor,
                        'showPageButtons',
                        checked
                      )
                    }
                  />
                </SettingRow>
                <SettingRow
                  title={t('layoutEditor.screenPages.swipePages')}
                  desc={t('layoutEditor.screenPages.swipePagesHint')}
                >
                  <Switch
                    size="small"
                    aria-label={t('layoutEditor.screenPages.swipePages')}
                    checked={monitor.swipePages === true}
                    onChange={(checked) =>
                      layouts.setRemotePageNavigation(
                        monitor,
                        'swipePages',
                        checked
                      )
                    }
                  />
                </SettingRow>
              </>
            )}
            {pages.length > 1 && (
              <>
                <SettingRow
                  stacked
                  title={t('layoutEditor.screenPages.order')}
                  desc={t('layoutEditor.screenPages.position', {
                    position: activeIndex + 1,
                    total: pages.length,
                  })}
                >
                  <Space wrap>
                    <Button
                      size="small"
                      icon={<ArrowUp size={PAGE_ACTION_ICON_SIZE} />}
                      disabled={activeIndex === 0}
                      onClick={() =>
                        layouts.moveScreenPage(monitor, activeId, -1)
                      }
                    >
                      {t('layoutEditor.screenPages.moveEarlier')}
                    </Button>
                    <Button
                      size="small"
                      icon={<ArrowDown size={PAGE_ACTION_ICON_SIZE} />}
                      disabled={activeIndex === pages.length - 1}
                      onClick={() =>
                        layouts.moveScreenPage(monitor, activeId, 1)
                      }
                    >
                      {t('layoutEditor.screenPages.moveLater')}
                    </Button>
                  </Space>
                </SettingRow>
                <div>
                  <Popconfirm
                    title={t('layoutEditor.screenPages.deleteConfirm')}
                    onConfirm={() =>
                      runInAction(() => {
                        layouts.deleteScreenPage(layout, monitor, activeId);
                        bindings.removeActionOverrides([
                          showActionId,
                          holdActionId,
                        ]);
                      })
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
                </div>
              </>
            )}
          </Card>

          <Card title={t('widgetSettings.groups.background')}>
            <div className={styles.backgroundActions}>
              <BackgroundControls
                monitorName={monitorName}
                onPicked={() => undefined}
              />
            </div>
          </Card>

          <Card
            title={t('layoutEditor.screenPages.globalHotkeys', {
              defaultValue: 'Global hotkeys',
            })}
            defaultOpen
          >
            <p className={styles.hint}>
              {t('layoutEditor.screenPages.globalHotkeysHint', {
                defaultValue:
                  'These bindings are shared with the app Hotkeys settings. Page keys act on the screen selected by the screen keys.',
              })}
            </p>
            {globalActions.map((operation) => {
              const action = bindings.actionById(screenPageActionId(operation));

              return (
                action && <BindingSummaryRow key={action.id} action={action} />
              );
            })}
          </Card>
        </PanelWidgetProvider>
      </div>
    );
  }
);
