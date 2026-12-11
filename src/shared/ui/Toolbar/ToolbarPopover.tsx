import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import { observer } from 'mobx-react-lite';

import { cx } from '@shared/lib/class-names';

import styles from './ToolbarPopover.module.scss';

/** Room between the trigger and a detached panel, and the window's edge. */
const DETACHED_GAP_PX = 6;
const DETACHED_WIDE_WIDTH_PX = 300;

interface PopoverControl {
  isOpen: boolean;
  toggle: () => void;
  close: () => void;
}

interface ToolbarPopoverProps {
  trigger: (control: PopoverControl) => ReactNode;
  children: (control: PopoverControl) => ReactNode;
  /** Align with a trigger edge, or center under the positioned toolbar. */
  align?: 'start' | 'end' | 'center';
  isWide?: boolean;
  /**
   * Drawn over the whole window rather than inside the trigger's box: for a
   * trigger in a narrow column that clips what overflows it.
   */
  isDetached?: boolean;
  /** Focus the first menu item on open and restore the trigger on dismissal. */
  managesMenuFocus?: boolean;
}

/**
 * Prefer opening below the trigger, then above it, then shift the panel
 * inside the window if neither side has enough room.
 */
const detachedPlacementOf = (
  trigger: HTMLElement,
  panel: HTMLElement,
  align: 'start' | 'end'
) => {
  const bounds = trigger.getBoundingClientRect();
  const { height } = panel.getBoundingClientRect();
  const below = bounds.bottom + DETACHED_GAP_PX;
  const above = bounds.top - DETACHED_GAP_PX - height;
  const bottomLimit = window.innerHeight - DETACHED_GAP_PX - height;
  let top = below;

  if (below > bottomLimit) {
    top = above >= DETACHED_GAP_PX ? above : bottomLimit;
  }

  top = Math.max(DETACHED_GAP_PX, top);

  if (align === 'end') {
    return {
      top: `${top}px`,
      right: `${Math.max(DETACHED_GAP_PX, window.innerWidth - bounds.right)}px`,
      left: 'auto',
    };
  }

  const rightmostLeft =
    window.innerWidth - DETACHED_WIDE_WIDTH_PX - DETACHED_GAP_PX;

  return {
    top: `${top}px`,
    right: 'auto',
    left: `${Math.max(DETACHED_GAP_PX, Math.min(bounds.left, rightmostLeft))}px`,
  };
};

/**
 * A panel under a control of the bar, closed by a click elsewhere or Escape.
 *
 * The panel stays mounted while closed: a file picker or a dialog opened from
 * one of its rows outlives the panel closing behind it.
 */
export const ToolbarPopover = observer(
  ({
    trigger,
    children,
    align = 'start',
    isWide = false,
    isDetached = false,
    managesMenuFocus = false,
  }: ToolbarPopoverProps) => {
    const [isOpen, setIsOpen] = useState(false);
    const rootRef = useRef<HTMLDivElement | null>(null);
    const panelRef = useRef<HTMLDivElement | null>(null);
    const close = useCallback(() => {
      if (
        managesMenuFocus &&
        panelRef.current?.contains(document.activeElement)
      ) {
        rootRef.current
          ?.querySelector('button')
          ?.focus({ preventScroll: true });
      }

      setIsOpen(false);
    }, [managesMenuFocus]);
    const control: PopoverControl = {
      isOpen,
      toggle: () => setIsOpen(!isOpen),
      close,
    };
    const dismissOnEscape = useEffectEvent(close);

    useLayoutEffect(() => {
      const root = rootRef.current;
      const panel = panelRef.current;

      if (!isOpen || !isDetached || !root || !panel) {
        return;
      }

      const updatePlacement = () => {
        Object.assign(
          panel.style,
          detachedPlacementOf(root, panel, align === 'end' ? 'end' : 'start')
        );
      };

      updatePlacement();
      window.addEventListener('resize', updatePlacement);
      window.addEventListener('scroll', updatePlacement, true);

      return () => {
        window.removeEventListener('resize', updatePlacement);
        window.removeEventListener('scroll', updatePlacement, true);
      };
    }, [align, isDetached, isOpen]);

    useLayoutEffect(() => {
      if (isOpen && managesMenuFocus) {
        panelRef.current
          ?.querySelector<HTMLButtonElement>('button:not(:disabled)')
          ?.focus({ preventScroll: true });
      }
    }, [isOpen, managesMenuFocus]);

    useEffect(() => {
      if (!isOpen) {
        return;
      }

      const handleKeyDown = (event: KeyboardEvent) => {
        if (event.key === 'Escape') {
          dismissOnEscape();
        }
      };

      // A detached panel lives outside the trigger's box: a click in either
      // is a click inside.
      const handleMouseDown = (event: MouseEvent) => {
        const target = event.target as Node;
        const isInside =
          rootRef.current?.contains(target) ||
          panelRef.current?.contains(target);

        if (!isInside) {
          setIsOpen(false);
        }
      };

      document.addEventListener('keydown', handleKeyDown);
      document.addEventListener('mousedown', handleMouseDown);

      return () => {
        document.removeEventListener('keydown', handleKeyDown);
        document.removeEventListener('mousedown', handleMouseDown);
      };
    }, [isOpen]);

    const panel = (
      <div
        ref={panelRef}
        className={cx(
          styles.panel,
          align === 'end' && styles.panelEnd,
          align === 'center' && styles.panelCentered,
          isWide && styles.panelWide,
          isDetached && styles.panelDetached
        )}
        hidden={!isOpen}
      >
        {children(control)}
      </div>
    );

    return (
      <div
        ref={rootRef}
        className={cx(styles.root, align === 'center' && styles.rootCentered)}
      >
        {trigger(control)}

        {isDetached ? createPortal(panel, document.body) : panel}
      </div>
    );
  }
);
