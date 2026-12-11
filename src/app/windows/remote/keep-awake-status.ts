import { Check, CircleAlert, Hourglass, Sun } from 'lucide-react';

interface KeepAwakeStatus {
  failed: boolean;
  active: boolean;
  pending: boolean;
  videoFallback: boolean;
}

export const getKeepAwakeStatus = ({
  failed,
  active,
  pending,
  videoFallback,
}: KeepAwakeStatus) => {
  if (failed) {
    return {
      icon: CircleAlert,
      description: videoFallback
        ? ('settingsPage.remote.keepAwakeVideoFailed' as const)
        : ('settingsPage.remote.keepAwakeFailed' as const),
    };
  }

  if (active) {
    return {
      icon: Check,
      description: videoFallback
        ? ('settingsPage.remote.keepAwakeVideoActive' as const)
        : undefined,
    };
  }

  if (pending) {
    return {
      icon: Hourglass,
      description: 'settingsPage.remote.keepAwakePending' as const,
    };
  }

  return { icon: Sun, description: undefined };
};
