import type { WidgetMount } from '@widgets/widget-mount';
import { SAFE_REJOIN_MANIFEST } from './manifest';
import { SafeRejoinWidgetStore } from './safe-rejoin.store';
import { SafeRejoinWidget } from './SafeRejoinWidget';

export const mount: WidgetMount = {
  id: SAFE_REJOIN_MANIFEST.id,
  component: SafeRejoinWidget,
  store: (context) => new SafeRejoinWidgetStore(context),
};
