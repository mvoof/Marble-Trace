import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Button, Input, Popconfirm, Select, Space } from 'antd';
import { ChevronLeft, ChevronRight, Plus } from 'lucide-react';
import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useBindingsStore } from '@features/hotkey-bindings/bindings-context';
import { useBindingsUiStore } from '@features/hotkey-bindings/bindings-ui-context';
import { useDeviceInputStore } from '@features/hotkey-bindings/device-input-context';
import {
  actionLabel,
  bindingLabel,
} from '@features/hotkey-bindings/binding-labels';
import { screenPageActionId } from '@features/hotkey-bindings/screen-page-actions';
import { bindingKey } from '@shared/contracts/input-bindings';
import { screenPages, startingScreenPage } from '@shared/lib/screen-pages';

export const ScreenPageControls = observer(
  ({
    monitorName,
    settings = false,
  }: {
    monitorName: string;
    settings?: boolean;
  }) => {
    const layouts = useLayoutsStore();
    const bindings = useBindingsStore();
    const bindingsUi = useBindingsUiStore();
    const devices = useDeviceInputStore();
    const { t } = useTranslation('main-app');
    const layout = layouts.editingLayout;
    const monitor = layouts.monitorByName(monitorName);

    if (!layout || !monitor) {
      return null;
    }

    const pages = screenPages(monitor);
    const activeId = layouts.screenPageId(layout, monitor);
    const activePage = pages.find((page) => page.id === activeId);
    const activeIndex = pages.findIndex((page) => page.id === activeId);
    const previousLabel = t('layoutEditor.screenPages.previous', {
      defaultValue: 'Previous page',
    });
    const nextLabel = t('layoutEditor.screenPages.next', {
      defaultValue: 'Next page',
    });
    const addLabel = t('layoutEditor.screenPages.add', {
      defaultValue: 'Add page',
    });

    return (
      <Space wrap>
        <Button
          aria-label={previousLabel}
          title={previousLabel}
          icon={<ChevronLeft size={16} />}
          disabled={pages.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, -1)}
        />
        <Select
          aria-label={t('layoutEditor.screenPages.active', {
            defaultValue: 'Active page',
          })}
          value={activeId}
          options={pages.map((page, index) => ({
            value: page.id,
            label:
              page.name ||
              t('layoutEditor.screenPages.number', {
                defaultValue: 'Page {{number}}',
                number: index + 1,
              }),
          }))}
          onChange={(pageId) =>
            layouts.selectScreenPage(layout, monitor, pageId)
          }
        />
        <Button
          aria-label={nextLabel}
          title={nextLabel}
          icon={<ChevronRight size={16} />}
          disabled={pages.length < 2}
          onClick={() => layouts.cycleScreenPage(layout, monitor, 1)}
        />
        <Button
          aria-label={addLabel}
          title={addLabel}
          icon={<Plus size={16} />}
          onClick={() => layouts.addScreenPage(layout, monitor)}
        />
        {settings && (
          <>
            <Input
              key={activeId}
              aria-label={t('layoutEditor.screenPages.name', {
                defaultValue: 'Page name',
              })}
              placeholder={t('layoutEditor.screenPages.name', {
                defaultValue: 'Page name',
              })}
              defaultValue={activePage?.name}
              onBlur={(event) => {
                if (event.target.value.trim() !== activePage?.name) {
                  layouts.renameScreenPage(
                    monitor,
                    activeId,
                    event.target.value
                  );
                }
              }}
              onPressEnter={(event) => event.currentTarget.blur()}
            />
            <Button
              disabled={startingScreenPage(monitor) === activeId}
              onClick={() => layouts.setStartingScreenPage(monitor, activeId)}
            >
              {startingScreenPage(monitor) === activeId
                ? t('layoutEditor.screenPages.starting', {
                    defaultValue: 'Starting page',
                  })
                : t('layoutEditor.screenPages.makeStarting', {
                    defaultValue: 'Make starting page',
                  })}
            </Button>
            <Button
              disabled={activeIndex === 0}
              onClick={() => layouts.moveScreenPage(monitor, activeId, -1)}
            >
              {t('layoutEditor.screenPages.moveEarlier', {
                defaultValue: 'Move page earlier',
              })}
            </Button>
            <Button
              disabled={activeIndex === pages.length - 1}
              onClick={() => layouts.moveScreenPage(monitor, activeId, 1)}
            >
              {t('layoutEditor.screenPages.moveLater', {
                defaultValue: 'Move page later',
              })}
            </Button>
            <Popconfirm
              title={t('layoutEditor.screenPages.deleteConfirm', {
                defaultValue: 'Delete this page and its widgets?',
              })}
              onConfirm={() =>
                layouts.deleteScreenPage(layout, monitor, activeId)
              }
            >
              <Button danger disabled={pages.length < 2}>
                {t('layoutEditor.screenPages.delete', {
                  defaultValue: 'Delete page',
                })}
              </Button>
            </Popconfirm>
            {pages.length > 1 &&
              ['previous', 'next', 'show', 'hold'].map((operation) => {
                const pageId =
                  operation === 'show' || operation === 'hold' ? activeId : '';
                const actionId = screenPageActionId(
                  operation,
                  layout.id,
                  monitor.name,
                  pageId
                );
                const action = bindings.actionById(actionId);

                if (!action) {
                  return null;
                }

                return (
                  <div key={actionId}>
                    <Button onClick={() => bindingsUi.startCapture(actionId)}>
                      {actionLabel(
                        { ...action, target: undefined },
                        bindings.registry,
                        t
                      )}
                    </Button>
                    {bindings.bindingsFor(actionId).map((binding) => (
                      <Button
                        key={bindingKey(binding)}
                        onClick={() =>
                          bindings.removeBinding(actionId, binding)
                        }
                      >
                        {bindingLabel(
                          binding,
                          binding.kind === 'device'
                            ? devices.deviceById(binding.deviceId)
                            : undefined,
                          t
                        )}{' '}
                        ×
                      </Button>
                    ))}
                  </div>
                );
              })}
          </>
        )}
      </Space>
    );
  }
);
