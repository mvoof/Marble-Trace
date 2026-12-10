import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Button } from 'antd';
import { Plus, X } from 'lucide-react';

import { bindingKey } from '@shared/contracts/input-bindings';
import { useBindingsStore } from './bindings-context';
import { useBindingsUiStore } from './bindings-ui-context';
import { useDeviceInputStore } from './device-input-context';
import { actionLabel, bindingLabel } from './binding-labels';
import type { HotkeyAction } from './binding-types';
import styles from './BindingSummaryRow.module.scss';

const ADD_ICON_SIZE = 12;
const REMOVE_ICON_SIZE = 11;

export const BindingSummaryRow = observer(
  ({
    action,
    hideTarget = false,
  }: {
    action: HotkeyAction;
    hideTarget?: boolean;
  }) => {
    const bindings = useBindingsStore();
    const bindingsUi = useBindingsUiStore();
    const deviceInput = useDeviceInputStore();
    const { t } = useTranslation('main-app');
    const actionBindings = bindings.bindingsFor(action.id);

    return (
      <div className={styles.row}>
        <span className={styles.action}>
          {actionLabel(
            hideTarget ? { ...action, target: undefined } : action,
            bindings.registry,
            t
          )}
        </span>

        <span className={styles.chips}>
          {actionBindings.length === 0 ? (
            <span className={styles.unbound}>{t('bindings.unbound')}</span>
          ) : (
            actionBindings.map((binding) => (
              <span key={bindingKey(binding)} className={styles.chip}>
                {bindingLabel(
                  binding,
                  binding.kind === 'device'
                    ? deviceInput.deviceById(binding.deviceId)
                    : undefined,
                  t
                )}
                <button
                  type="button"
                  className={styles.remove}
                  aria-label={t('bindings.removeBinding')}
                  onClick={() => bindings.removeBinding(action.id, binding)}
                >
                  <X size={REMOVE_ICON_SIZE} />
                </button>
              </span>
            ))
          )}
          <Button
            size="small"
            icon={<Plus size={ADD_ICON_SIZE} />}
            aria-label={t('bindings.addBinding')}
            onClick={() => bindingsUi.startCapture(action.id)}
          />
        </span>
      </div>
    );
  }
);
