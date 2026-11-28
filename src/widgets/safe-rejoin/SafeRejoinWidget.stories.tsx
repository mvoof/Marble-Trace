import type { Meta, StoryObj } from '@storybook/react-vite';
import {
  defineWidgetStories,
  previewScenario,
} from '@/storybook/define-widget-stories';
import { SAFE_REJOIN_MANIFEST } from './manifest';
import { SafeRejoinWidget } from './SafeRejoinWidget';

const meta: Meta = {
  title: 'Widgets/SafeRejoinWidget',
  ...defineWidgetStories({
    widget: SafeRejoinWidget,
    size: {
      width: SAFE_REJOIN_MANIFEST.designWidth,
      height: SAFE_REJOIN_MANIFEST.designHeight,
    },
  }),
};

export default meta;
type Story = StoryObj;

export const Hold: Story = {
  parameters: previewScenario('safe-rejoin-hold'),
};

export const Clear: Story = {
  parameters: previewScenario('safe-rejoin-clear'),
};

export const StatusOnly: Story = {
  ...Hold,
  args: { showTimer: false },
};
