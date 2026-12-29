import {
  type ComponentProps,
  createContext,
  type ReactNode,
  type RefObject,
  useContext,
  useEffect,
  useRef,
} from 'react';
import { isFresh, reached, reveal, type Target, useTarget } from '@/state/reveal';
import { TextField } from '@/ui/TextField';

/** The item the inputs inside are editing. */
export const ItemContext = createContext<string | null>(null);

const WithinContext = createContext('');

/**
 * The inputs inside hold a part of the item and declare `place` relative to that part, for example an
 * example.
 */
export function PlaceWithin({ at, children }: { at: string; children: ReactNode }) {
  const outer = useContext(WithinContext);
  return <WithinContext value={`${outer}${at}`}>{children}</WithinContext>;
}

/** The input's address from the root of the item. */
function useFull(pointer: string | undefined): string | undefined {
  const within = useContext(WithinContext);
  return pointer === undefined ? undefined : `${within}${pointer}`;
}

/** Calls `show` when someone wants to go to this exact field. `place` is the field's address. */
export function useReveal(place: string | undefined, show: (target: Target) => void): void {
  const id = useContext(ItemContext);
  const pointer = useFull(place);
  const target = useTarget((state) =>
    state.target && state.target.id === id && state.target.pointer === pointer
      ? state.target
      : null,
  );
  const latest = useRef(show);
  latest.current = show;
  useEffect(() => {
    if (!target || !isFresh(target)) return;
    latest.current(target);
    reached(target);
  }, [target]);
}

/** Focuses a field of the item being edited, for example after a fix button vanishes along with the error. */
export function useGoTo(): (place: string, at: number) => void {
  const id = useContext(ItemContext);
  const within = useContext(WithinContext);
  return (place, at) => {
    if (id) reveal({ id, pointer: `${within}${place}`, from: at, to: at, focus: true });
  };
}

/** As above for a container of many fields: opens the closed part so the wanted field shows. */
export function useRevealWithin(place: string | undefined, open: (rest: string) => void): void {
  const id = useContext(ItemContext);
  const pointer = useFull(place);
  const target = useTarget((state) =>
    pointer !== undefined &&
    state.target?.id === id &&
    state.target.pointer.startsWith(`${pointer}/`)
      ? state.target
      : null,
  );
  const latest = useRef(open);
  latest.current = open;
  useEffect(() => {
    if (target && isFresh(target)) latest.current(target.pointer.slice((pointer?.length ?? 0) + 1));
  }, [target, pointer]);
}

/** As above while this very field is being replaced by its read view. */
export function useRevealBefore(place: string, hidden: boolean, open: () => void): void {
  const id = useContext(ItemContext);
  const pointer = useFull(place);
  const wanted = useTarget(
    ({ target }) => hidden && target?.id === id && target.pointer === pointer && isFresh(target),
  );
  const latest = useRef(open);
  latest.current = open;
  useEffect(() => {
    if (wanted) latest.current();
  }, [wanted]);
}

type TextInput = HTMLInputElement | HTMLTextAreaElement;

/** Selects a stretch in the input, scrolls to it and flashes the border so the eye finds it. */
export function useRevealText(
  pointer: string | undefined,
  input: RefObject<TextInput | null>,
): void {
  useReveal(pointer, ({ from, to, focus }) => {
    const field = input.current;
    if (!field) return;
    if (focus) field.focus();
    led.set(field, `${from} ${to}`);
    field.setSelectionRange(from, to);
    field.scrollIntoView({ block: 'nearest' });
    scrollToLetter(field, from);
    flash(field);
  });
}

const led = new WeakMap<TextInput, string>();

/**
 * `true` once when the app, not the user, made the selection now in `field`: being led to a word is
 * no reason to offer things to do with it.
 */
export function isLed(field: TextInput): boolean {
  const isSame = led.get(field) === `${field.selectionStart} ${field.selectionEnd}`;
  led.delete(field);
  return isSame;
}

/**
 * WebKit does not scroll to a new selection on its own. These inputs do not wrap, so computing by ratio is
 * enough.
 */
function scrollToLetter(field: TextInput, at: number): void {
  const lines = field.value.split('\n');
  const before = field.value.slice(0, at).split('\n');
  const longest = Math.max(1, ...lines.map(({ length }) => length));
  const across = ((before.at(-1)?.length ?? 0) / longest) * field.scrollWidth;
  const down = ((before.length - 0.5) / lines.length) * field.scrollHeight;
  field.scrollLeft = Math.max(0, across - field.clientWidth / 2);
  field.scrollTop = Math.max(0, down - field.clientHeight / 2);
}

/** Scrolls there and flashes the border, for places that cannot take typing, like a label or a file. */
export function useRevealMark(pointer: string, element: RefObject<HTMLElement | null>): void {
  useReveal(pointer, () => {
    if (!element.current) return;
    element.current.scrollIntoView({ block: 'nearest' });
    flash(element.current);
  });
}

const FLASH = 1_200;

export function flash(element: Element): void {
  element.animate?.([{ outline: '2px solid var(--focus)' }, { outline: '2px solid transparent' }], {
    duration: FLASH,
    easing: 'ease-in',
  });
}

/** A labelled input that a search result can open. */
export function PlacedTextField({
  place,
  ...rest
}: ComponentProps<typeof TextField> & { place: string }) {
  const input = useRef<HTMLInputElement>(null);
  useRevealText(place, input);
  return <TextField ref={input} {...rest} />;
}

/** A plain input that a search result can open. */
export function PlacedInput({
  place,
  ...rest
}: ComponentProps<'input'> & { place: string | undefined }) {
  const input = useRef<HTMLInputElement>(null);
  useRevealText(place, input);
  return <input ref={input} {...rest} />;
}
