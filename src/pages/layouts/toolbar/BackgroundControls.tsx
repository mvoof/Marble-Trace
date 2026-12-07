import { useRef, type ChangeEvent } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Image, ImageOff } from 'lucide-react';

import { useLayoutsStore } from '@entities/layout/layouts-context';
import { useLayoutEditorUiStore } from '@features/layout-editor/layout-editor-ui-context';

import { ToolbarMenuItem } from '@shared/ui/Toolbar/ToolbarMenuItem';

const ACCEPTED_IMAGES = 'image/png,image/jpeg,image/webp,image/avif,image/gif';

export const BackgroundControls = observer(
  ({
    monitorName,
    onPicked,
  }: {
    monitorName?: string;
    onPicked: () => void;
  }) => {
    const layouts = useLayoutsStore();
    const editorUi = useLayoutEditorUiStore();
    const { t } = useTranslation('main-app');
    const inputRef = useRef<HTMLInputElement | null>(null);
    const targetRef = useRef<{ monitorName: string; layoutId: string } | null>(
      null
    );
    const background =
      monitorName && layouts.editingLayout?.backgroundImages?.[monitorName];

    const handlePick = (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      const target = targetRef.current;

      event.target.value = '';
      targetRef.current = null;
      void editorUi.setBackgroundFromFile(file, target);
    };

    return (
      <>
        <input
          ref={(node) => {
            inputRef.current = node;

            if (node) {
              node.oncancel = () => editorUi.setUploadingBackground(false);
            }
          }}
          type="file"
          accept={ACCEPTED_IMAGES}
          aria-label={t('layoutEditor.backgroundImageAria')}
          hidden
          onChange={handlePick}
        />

        <ToolbarMenuItem
          icon={Image}
          label={t('layoutEditor.setBackgroundTooltip')}
          isDisabled={!monitorName || editorUi.isUploadingBackground}
          onClick={() => {
            const layoutId = layouts.editingLayoutId;

            if (inputRef.current && monitorName && layoutId) {
              targetRef.current = { monitorName, layoutId };
              editorUi.setUploadingBackground(true);
              inputRef.current.click();
            }

            onPicked();
          }}
        />

        {background && monitorName && (
          <ToolbarMenuItem
            icon={ImageOff}
            label={t('layoutEditor.clearBackgroundTooltip')}
            onClick={() => {
              editorUi.clearBackground(monitorName);
              onPicked();
            }}
          />
        )}
      </>
    );
  }
);
