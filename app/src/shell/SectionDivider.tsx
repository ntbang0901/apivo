import type { KeyboardEvent, PointerEvent, RefObject } from 'react';
import { t } from '@/i18n';
import { recall, remember } from '@/state/memory';
import styles from './SidebarSections.module.css';
import { LEAST_SECTION, sectionKey } from './sectionSizes';

const STEP = 16;

const openSectionsOf = (stack: HTMLElement) => [
  ...stack.querySelectorAll<HTMLElement>('[data-section][data-open]'),
];

/** Ghi phần chỗ của mọi mục đang mở, rồi báo cho chúng vẽ lại. */
function keep(sizes: Map<string, number | null>): void {
  for (const [id, size] of sizes) remember(sectionKey(id), size, 'app');
  remember('size sections', recall('size sections', 0, 'app') + 1, 'app');
}

/** Đổi chỗ giữa mục `id` và mục đang mở ngay trên nó thêm `by` pixel. */
function resize(stack: HTMLElement, id: string, by: number, from: Map<string, number>): void {
  const ids = [...from.keys()];
  const above = ids[ids.indexOf(id) - 1];
  if (!above) return;
  const [a, b] = [from.get(above) ?? 0, from.get(id) ?? 0];
  const moved = Math.max(Math.min(by, b - LEAST_SECTION), LEAST_SECTION - a);
  const next = new Map(from);
  next.set(above, a + moved);
  next.set(id, b - moved);
  if (stack.isConnected) keep(next);
}

const heights = (stack: HTMLElement) =>
  new Map(openSectionsOf(stack).map((one) => [one.dataset.section ?? '', one.offsetHeight]));

interface Props {
  id: string;
  stack: RefObject<HTMLDivElement | null>;
  /** Phần trăm chỗ của mục ngay trên, trong hai mục mà vạch này chia. */
  share: number;
}

/** Vạch kéo được giữa hai mục đang mở. */
export function SectionDivider({ id, stack, share }: Props) {
  const drag = (event: PointerEvent<HTMLElement>) => {
    const box = stack.current;
    if (!box || event.button) return;
    const handle = event.currentTarget;
    const start = event.clientY;
    const from = heights(box);
    handle.setPointerCapture(event.pointerId);
    let last = start;
    let frame = 0;
    const follow = () => {
      frame = 0;
      resize(box, id, last - start, from);
    };
    const move = (moved: globalThis.PointerEvent) => {
      last = moved.clientY;
      frame ||= requestAnimationFrame(follow);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener(
      'lostpointercapture',
      () => {
        // Thả nhanh thì nhịp cuối còn đang đợi khung hình, không được bỏ mất nó.
        if (frame) cancelAnimationFrame(frame);
        follow();
        handle.removeEventListener('pointermove', move);
      },
      { once: true },
    );
  };
  const reset = () => {
    const box = stack.current;
    if (box) keep(new Map([...heights(box).keys()].map((one) => [one, null])));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const box = stack.current;
    const step = { ArrowUp: -STEP, ArrowDown: STEP }[event.key];
    if (box && step) resize(box, id, step, heights(box));
    else if (event.key === 'Enter') reset();
    else return;
    event.preventDefault();
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: thẻ hr không nhận phím và chuột
    <div
      role="separator"
      tabIndex={0}
      aria-label={t('Chiều cao mục thanh bên')}
      aria-orientation="horizontal"
      aria-valuenow={share}
      className={styles.divider}
      onPointerDown={drag}
      onDoubleClick={reset}
      onKeyDown={onKeyDown}
    />
  );
}
