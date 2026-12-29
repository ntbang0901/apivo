import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { usePages } from '../../../parts/table/pages';
import styles from './BytesView.module.css';

const WIDTH = 16;
const ROW = 20;
/** Rows asked for at a time. */
const PAGE = 1024;
/** WebKit's scroll bar breaks when a box is taller than about 33 million pixels. */
const TALLEST = 8_000_000;

/** The body's bytes, 16 per line, with the readable text. */
export function BytesView({ id, size }: { id: string; size: number }) {
  const box = useRef<HTMLDivElement>(null);
  const rows = Math.ceil(size / WIDTH);
  const [height, setHeight] = useState(400);
  /** The top row. Kept separately, since on a large body one scroll bar pixel is many rows. */
  const [top, setTop] = useHeld('bytes', 0, id);
  const moved = useRef(-1);
  const visible = Math.ceil(height / ROW);
  const last = Math.max(0, rows - Math.floor(height / ROW));
  const tall = Math.min(rows * ROW, TALLEST);
  const reach = Math.max(1, tall - height);

  useEffect(() => {
    if (!box.current) return;
    const watcher = new ResizeObserver(([entry]) => setHeight(entry?.contentRect.height ?? 400));
    watcher.observe(box.current);
    return () => watcher.disconnect();
  }, []);

  const pages = usePages(id, PAGE, async (from, count) => {
    const hex = await call('response.bytes', {
      id,
      from: from * WIDTH,
      count: count * WIDTH,
    });
    return Array.from({ length: Math.ceil(hex.length / (WIDTH * 2)) }, (_, row) =>
      hex.slice(row * WIDTH * 2, (row + 1) * WIDTH * 2),
    );
  });
  const first = Math.floor(top);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `pages` changes every render
  useEffect(() => pages.want(first, Math.min(rows - 1, first + visible)), [first, visible, rows]);

  const go = (row: number) => {
    const next = Math.max(0, Math.min(last, row));
    setTop(next);
    if (!box.current) return;
    box.current.scrollTop = (next / Math.max(1, last)) * reach;
    moved.current = box.current.scrollTop;
  };
  const latest = useRef(go);
  latest.current = go;
  const current = useRef(top);
  current.current = top;
  useEffect(() => {
    const element = box.current;
    // The browser would scroll by pixels of the shrunken box, jumping thousands of rows.
    const wheel = (event: WheelEvent) => {
      if (event.ctrlKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
      event.preventDefault();
      latest.current(current.current + event.deltaY / ROW);
    };
    element?.addEventListener('wheel', wheel, { passive: false });
    return () => element?.removeEventListener('wheel', wheel);
  }, []);

  // Puts the scroll bar back when the pane was just rebuilt, shown or resized.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `height` is when to restore
  useEffect(() => {
    if (current.current > 0) latest.current(current.current);
  }, [height]);

  const keyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: visible - 1, PageUp: 1 - visible }[
      event.key
    ];
    if (step) go(first + step);
    else if (event.key === 'Home') go(0);
    else if (event.key === 'End') go(last);
    else return;
    event.preventDefault();
  };

  return (
    <section
      ref={box}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: focus is needed here to scroll by keyboard
      tabIndex={0}
      aria-label={t('Bytes of the body')}
      className={styles.bytes}
      onKeyDown={keyDown}
      onScroll={({ currentTarget: { scrollTop } }) => {
        // Only listens to the user dragging the scroll bar, not to `go` having just set it.
        if (Math.abs(scrollTop - moved.current) < 2) return;
        moved.current = scrollTop;
        setTop(Math.round((scrollTop / reach) * last));
      }}
    >
      <div style={{ height: tall }}>
        <div className={styles.window} style={{ height }}>
          {Array.from({ length: Math.min(visible + 1, rows - first) }, (_, index) => {
            const row = first + index;
            const hex = pages.at(row);
            return (
              <div key={row} className={styles.row}>
                <span className={styles.offset}>{(row * WIDTH).toString(16).padStart(8, '0')}</span>
                <span>{hex && spaced(hex)}</span>
                <span className={styles.letters}>{hex && lettersOf(hex)}</span>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

const pairs = (hex: string) => hex.match(/../g) ?? [];

/** A wider gap in the middle, for easier counting. */
function spaced(hex: string): string {
  const all = pairs(hex);
  const text = `${all.slice(0, 8).join(' ')}  ${all.slice(8).join(' ')}`;
  return text.padEnd(WIDTH * 3);
}

const lettersOf = (hex: string) =>
  pairs(hex)
    .map((pair) => {
      const code = Number.parseInt(pair, 16);
      return code >= 32 && code < 127 ? String.fromCharCode(code) : '·';
    })
    .join('');
