import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { useState } from 'react';
import { Button, Select } from 'antd';
import { ChevronLeft, ChevronRight, Files, Plus } from 'lucide-react';

import { useLayoutsStore } from '@entities/layout/layouts-context';
import type {
  LayoutMonitor,
  SavedLayout,
} from '@shared/contracts/widget-settings';
import { screenPages } from '@shared/lib/screen-pages';
import { ToolbarButton } from '@shared/ui/Toolbar/ToolbarButton';
import {
  ToolbarMenuItem,
  ToolbarMenuList,
} from '@shared/ui/Toolbar/ToolbarMenuItem';
import { ToolbarPopover } from '@shared/ui/Toolbar/ToolbarPopover';

import styles from './ScreenPageControls.module.scss';

const PAGE_ACTION_ICON_SIZE = 14;
const PAGE_SELECT_LIST_HEIGHT = 224;

export const usePageOptions = (monitor: LayoutMonitor | undefined) => {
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

export const ScreenPageMenu = observer(
  ({
    layout,
    monitor,
    close,
  }: {
    layout: SavedLayout;
    monitor: LayoutMonitor;
    close: () => void;
  }) => {
    const layouts = useLayoutsStore();
    const { t } = useTranslation('main-app');
    const options = usePageOptions(monitor);
    const activeId = layouts.screenPageId(layout, monitor);

    return (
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
    );
  }
);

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
              <ScreenPageMenu layout={layout} monitor={monitor} close={close} />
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
