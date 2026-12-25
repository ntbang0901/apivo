import {
  type ComponentProps,
  createContext,
  type RefObject,
  useContext,
  useEffect,
  useRef,
} from 'react';
import { isFresh, reached, type Target, useTarget } from '@/state/reveal';

/** Phần tử mà các ô nhập bên trong đang sửa. */
export const ItemContext = createContext<string | null>(null);

/** Gọi `show` khi có người muốn tới đúng ô này. `pointer` là địa chỉ của ô trong phần tử. */
export function useReveal(pointer: string | undefined, show: (target: Target) => void): void {
  const id = useContext(ItemContext);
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

/** Như trên cho khung chứa nhiều ô: mở phần đang đóng ra để ô cần tới hiện lên. */
export function useRevealWithin(pointer: string | undefined, open: (rest: string) => void): void {
  const id = useContext(ItemContext);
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

/** Như trên khi chính ô này đang được thay bằng dạng để đọc. */
export function useRevealBefore(pointer: string, hidden: boolean, open: () => void): void {
  const id = useContext(ItemContext);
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

/** Bôi chọn đoạn chữ trong ô nhập, cuộn tới nó và nháy viền để mắt tìm ra. */
export function useRevealText(
  pointer: string | undefined,
  input: RefObject<TextInput | null>,
): void {
  useReveal(pointer, ({ from, to, focus }) => {
    const field = input.current;
    if (!field) return;
    if (focus) field.focus();
    field.setSelectionRange(from, to);
    field.scrollIntoView({ block: 'nearest' });
    // WebKit không tự cuộn ngang tới đoạn vừa chọn.
    const perLetter = field.scrollWidth / Math.max(1, field.value.length);
    if (!field.value.includes('\n')) {
      field.scrollLeft = Math.max(0, from * perLetter - field.clientWidth / 2);
    }
    flash(field);
  });
}

const FLASH = 1_200;

export function flash(element: Element): void {
  element.animate?.([{ outline: '2px solid var(--focus)' }, { outline: '2px solid transparent' }], {
    duration: FLASH,
    easing: 'ease-in',
  });
}

/** Ô nhập thường mà kết quả tìm mở tới được. */
export function PlacedInput({
  place,
  ...rest
}: ComponentProps<'input'> & { place: string | undefined }) {
  const input = useRef<HTMLInputElement>(null);
  useRevealText(place, input);
  return <input ref={input} {...rest} />;
}
