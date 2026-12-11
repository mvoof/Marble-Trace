import { useId, useState, type ReactNode } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import {
  Button,
  Checkbox,
  Flex,
  Input,
  InputNumber,
  Modal,
  Radio,
  Select,
  Tooltip,
  Typography,
} from 'antd';
import { TabletSmartphone } from 'lucide-react';

import { REMOTE_SCREEN_PRESET_GROUPS } from '@shared/lib/remote-screen';
import { useLayoutsStore } from '@entities/layout/layouts-context';

const ICON_SIZE = 12;
const MIN_SIDE = 240;
const MAX_SIDE = 4096;

const DEFAULT_PRESET = REMOTE_SCREEN_PRESET_GROUPS[0].presets[0];

interface AddRemoteScreenButtonProps {
  /**
   * Draws what opens the dialog instead of the default button — a row of the
   * editor bar's "…" menu.
   */
  renderTrigger?: (open: () => void, isDisabled: boolean) => ReactNode;
  dialogContainer?: () => HTMLElement;
}

/**
 * Adds a screen to the layout.
 *
 * One kind of screen, whoever opens it: a tablet in the garage and a browser
 * source in OBS read the same page, and the only thing that differs is what it
 * paints behind the widgets. So the dialog asks for a name, a size and whether
 * the ground is transparent — never for what the screen is *for*.
 *
 * The size is stored with the layout rather than read from whatever connects:
 * the editor has to work with the tablet switched off and in another room, so
 * the screen needs bounds of its own long before anything opens it.
 */
export const AddRemoteScreenButton = observer(
  ({ renderTrigger, dialogContainer }: AddRemoteScreenButtonProps) => {
    const layouts = useLayoutsStore();
    const { t } = useTranslation('main-app');
    const transparentHintId = useId();
    const nameErrorId = useId();
    const existingScreenHintId = useId();

    const [isOpen, setIsOpen] = useState(false);
    const [name, setName] = useState('');
    const [transparent, setTransparent] = useState(false);
    const [width, setWidth] = useState<number>(DEFAULT_PRESET.width);
    const [height, setHeight] = useState<number>(DEFAULT_PRESET.height);
    const [mode, setMode] = useState<'reuse' | 'new'>('new');
    const [selectedReusableSlug, setSelectedReusableSlug] =
      useState<string>('');
    const [didSubmit, setDidSubmit] = useState(false);

    const reusableScreens = layouts.reusableRemoteScreens;
    const hasReusable = reusableScreens.length > 0;
    const isReusing = hasReusable && mode === 'reuse';
    const reusableSlug = selectedReusableSlug || reusableScreens[0]?.slug;
    const reusableScreen = reusableScreens.find(
      (screen) => screen.slug === reusableSlug
    );
    const newName = name.trim() || t('layoutEditor.remoteScreenDefaultName');
    const screenName = isReusing ? reusableScreen?.name : newName;
    const hasDuplicateName = Boolean(
      screenName && layouts.monitorByName(screenName)
    );
    const showNameError = didSubmit && hasDuplicateName;
    const matchingScreenSlug =
      !isReusing && !hasDuplicateName && name.trim()
        ? reusableScreens.find((screen) => screen.name === newName)?.slug
        : undefined;
    const nameError = showNameError && (
      <Typography.Text id={nameErrorId} type="danger" role="alert">
        {t('layoutEditor.remoteScreenDuplicateName')}
      </Typography.Text>
    );

    const handleOpen = () => {
      setDidSubmit(false);
      setIsOpen(true);
      if (reusableScreens.length > 0) {
        setMode('reuse');
        setSelectedReusableSlug(reusableScreens[0]?.slug ?? '');
      } else {
        setMode('new');
      }
    };

    const presetOptions = REMOTE_SCREEN_PRESET_GROUPS.map((group) => ({
      label: t(`layoutEditor.remoteScreenPresetGroup.${group.id}`),
      options: group.presets.map((preset) => ({
        value: `${preset.width}x${preset.height}`,
        label: `${preset.label} · ${preset.width}×${preset.height}`,
      })),
    }));

    const handleConfirm = () => {
      setDidSubmit(true);

      if (hasDuplicateName) {
        return;
      }

      if (isReusing) {
        if (!reusableSlug || !reusableScreen) {
          return;
        }

        layouts.addExistingRemoteScreen(reusableSlug);
      } else {
        layouts.addRemoteScreen(
          newName,
          width,
          height,
          transparent ? 'transparent' : undefined
        );
      }

      setIsOpen(false);
      setName('');
      setSelectedReusableSlug('');
    };

    const handleChooseMatchingScreen = () => {
      if (!matchingScreenSlug) {
        return;
      }

      setSelectedReusableSlug(matchingScreenSlug);
      setMode('reuse');
    };

    const handlePreset = (value: string) => {
      const [presetWidth, presetHeight] = value.split('x').map(Number);

      setWidth(presetWidth);
      setHeight(presetHeight);
    };

    return (
      <>
        {renderTrigger ? (
          renderTrigger(handleOpen, !layouts.editingLayout)
        ) : (
          <Tooltip title={t('layoutEditor.addRemoteScreenTooltip')}>
            <Button
              size="small"
              icon={<TabletSmartphone size={ICON_SIZE} />}
              disabled={!layouts.editingLayout}
              onClick={handleOpen}
            >
              {t('layoutEditor.addRemoteScreen')}
            </Button>
          </Tooltip>
        )}

        <Modal
          getContainer={dialogContainer}
          open={isOpen}
          title={t('layoutEditor.addRemoteScreen')}
          okText={t('layoutEditor.addRemoteScreenConfirm')}
          cancelText={t('layoutEditor.cancel')}
          onOk={handleConfirm}
          onCancel={() => setIsOpen(false)}
        >
          <Flex vertical gap={12}>
            {hasReusable && (
              <Radio.Group
                value={mode}
                onChange={(event) =>
                  setMode(event.target.value as 'reuse' | 'new')
                }
                optionType="button"
                buttonStyle="solid"
                options={[
                  {
                    label: t('layoutEditor.remoteScreenModeReuse'),
                    value: 'reuse',
                  },
                  {
                    label: t('layoutEditor.remoteScreenModeNew'),
                    value: 'new',
                  },
                ]}
              />
            )}

            {isReusing ? (
              <>
                <Select
                  placeholder={t('layoutEditor.remoteScreenSelectExisting')}
                  value={reusableSlug}
                  status={showNameError ? 'error' : undefined}
                  aria-invalid={showNameError}
                  aria-describedby={showNameError ? nameErrorId : undefined}
                  onChange={setSelectedReusableSlug}
                  options={reusableScreens.map((screen) => ({
                    value: screen.slug ?? '',
                    label: `${screen.name} · ${screen.bounds.width}×${screen.bounds.height}${reusableScreens.some((other) => other.name === screen.name && other.slug !== screen.slug) ? ` · ${screen.slug}` : ''}${screen.background === 'transparent' ? ` · ${t('layoutEditor.remoteScreenTransparentSuffix')}` : ''}`,
                  }))}
                />
                {nameError}

                <Typography.Text type="secondary">
                  {t('layoutEditor.remoteScreenReuseHint')}
                </Typography.Text>
              </>
            ) : (
              <>
                <Input
                  placeholder={t('layoutEditor.remoteScreenNamePlaceholder')}
                  value={name}
                  status={showNameError ? 'error' : undefined}
                  aria-invalid={showNameError}
                  aria-describedby={
                    showNameError
                      ? nameErrorId
                      : matchingScreenSlug && existingScreenHintId
                  }
                  onChange={(event) => setName(event.target.value)}
                />
                {nameError}
                {matchingScreenSlug && (
                  <Flex align="center" gap="small" wrap>
                    <output id={existingScreenHintId}>
                      <Typography.Text type="secondary">
                        {t('layoutEditor.remoteScreenExistingName')}
                      </Typography.Text>
                    </output>
                    <Button size="small" onClick={handleChooseMatchingScreen}>
                      {t('layoutEditor.remoteScreenChooseExisting')}
                    </Button>
                  </Flex>
                )}

                <Select
                  options={presetOptions}
                  value={`${width}x${height}`}
                  onChange={handlePreset}
                />

                <Flex gap={8}>
                  <InputNumber
                    min={MIN_SIDE}
                    max={MAX_SIDE}
                    value={width}
                    prefix="W"
                    onChange={(value) => value !== null && setWidth(value)}
                  />

                  <InputNumber
                    min={MIN_SIDE}
                    max={MAX_SIDE}
                    value={height}
                    prefix="H"
                    onChange={(value) => value !== null && setHeight(value)}
                  />
                </Flex>

                <Checkbox
                  checked={transparent}
                  onChange={(event) => setTransparent(event.target.checked)}
                  aria-describedby={transparentHintId}
                >
                  {t('layoutEditor.remoteScreenTransparent')}
                </Checkbox>

                <Typography.Text id={transparentHintId} type="secondary">
                  {t('layoutEditor.remoteScreenTransparentHint')}
                </Typography.Text>

                <Typography.Text type="secondary">
                  {t('layoutEditor.addRemoteScreenHint')}
                </Typography.Text>
              </>
            )}
          </Flex>
        </Modal>
      </>
    );
  }
);
