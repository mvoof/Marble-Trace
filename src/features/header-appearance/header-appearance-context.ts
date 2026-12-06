import { createStoreContext } from '@shared/lib/store-context';
import type { HeaderAppearanceStore } from './header-appearance.store';

export const [HeaderAppearanceContext, useHeaderAppearanceStore] =
  createStoreContext<HeaderAppearanceStore>('HeaderAppearanceStore');
