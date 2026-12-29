import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { VariableCard } from './VariableCard';

const HOVER_DELAY = 300;

interface Opened {
  name: string;
  place: HTMLElement;
  editNow: boolean;
}

interface CardControl {
  /** Called as the mouse moves over the text. */
  hover: (event: MouseEvent) => void;
  /** Called when the mouse leaves the field. */
  leave: () => void;
  open: (place: HTMLElement, editNow: boolean) => void;
  card: ReactNode;
}

/**
 * The variable card of an input. `marksIn` returns the element holding the colored `{{variable}}` text; each
 * carries `data-variable`.
 */
export function useVariableCard(
  marksIn: () => HTMLElement | null,
  variables: VisibleVariable[] | undefined,
): CardControl {
  const [opened, setOpened] = useState<Opened | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  /** Opened by key, so closing returns the cursor to where you were typing. */
  const before = useRef<HTMLElement | null>(null);
  const open = (place: HTMLElement, editNow: boolean) => {
    before.current = document.activeElement as HTMLElement | null;
    setOpened({ name: place.dataset.variable ?? '', place, editNow });
  };
  const close = () => {
    const at = document.activeElement;
    // Tabbing out means the cursor is already somewhere new; do not pull it back.
    const isInside = !at || at === document.body || at.closest('[popover]') !== null;
    if (opened?.editNow && isInside) before.current?.focus();
    setOpened(null);
  };
  /** The variable text under the mouse. */
  const under = useRef<HTMLElement | null>(null);
  const mark = (chip: HTMLElement | null) => {
    if (under.current === chip) return;
    under.current?.removeAttribute('data-hover');
    under.current = chip;
    // The text layer is under the input, so `:hover` cannot reach it. CodeMirror gets `:hover` itself, and
    // redraws elements changed from outside.
    if (chip && !chip.closest('.cm-content')) chip.setAttribute('data-hover', '');
  };
  const hover = ({ clientX, clientY, buttons }: MouseEvent) => {
    clearTimeout(timer.current);
    // While typing in one card, hovering another variable must not lose the text.
    if (buttons || !variables || document.activeElement?.closest('[popover]')) return mark(null);
    // The colored layer may be under the input, so which variable the mouse is on has to be measured.
    const found = document
      .elementsFromPoint?.(clientX, clientY)
      .map((one) => one.closest<HTMLElement>('[data-variable], [data-from]'))
      .find((one) => one !== null);
    const chip = found && marksIn()?.contains(found) ? found : null;
    mark(chip);
    const name = chip?.dataset.variable;
    if (!chip || name === undefined) return;
    timer.current = setTimeout(() => {
      setOpened((now) => (now?.place === chip ? now : { name, place: chip, editNow: false }));
    }, HOVER_DELAY);
  };
  const leave = () => {
    clearTimeout(timer.current);
    mark(null);
  };
  const card = opened && variables && (
    <VariableCard key={opened.name} {...opened} variables={variables} onClose={close} />
  );
  return { hover, leave, open, card };
}
