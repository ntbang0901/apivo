import { type KeyboardEvent, useState } from 'react';
import type { MessageRow } from '@/engine/api';
import type { useMessages } from './useMessages';

/** The row pointed at, by position, so new messages do not change it. */
interface Cursor {
  position: number;
  row: MessageRow | null;
  isOpen: boolean;
}

interface Options {
  messages: ReturnType<typeof useMessages>;
  /** The filter being viewed. */
  era: string;
  reveal: (position: number) => void;
}

/** The message pointed at, and a second to compare times, by mouse or keyboard. */
export function useCursor({ messages, era, reveal }: Options) {
  const [cursor, setCursor] = useState<Cursor | null>(null);
  const [second, setSecond] = useState<Pick<Cursor, 'position' | 'row'> | null>(null);
  const { data, count } = messages;
  const total = data?.total ?? 0;

  // After changing the filter or deleting, the old position points at another message.
  const [before, setBefore] = useState({ era, total });
  if (before.era !== era || before.total !== total) {
    setBefore({ era, total });
    if (before.era !== era || total < before.total) {
      setCursor(null);
      setSecond(null);
    }
  }

  const loaded = cursor && messages.at(cursor.position);
  if (cursor && loaded && loaded !== cursor.row) {
    // Deleting then restoring makes the old position another message's, while the total never decreased.
    const isSame = !cursor.row || cursor.row.seq === loaded.seq;
    setCursor(isSame ? { ...cursor, row: loaded } : null);
    if (!isSame) setSecond(null);
  }
  const current = loaded ?? cursor?.row ?? null;
  const compared = second && (messages.at(second.position) ?? second.row);
  const isGone = !!cursor && !!data && cursor.position < data.base;

  const moveTo = (position: number, isComparing = false) => {
    if (!data || !count) return;
    const next = Math.max(data.base, Math.min(total - 1, position));
    const row = messages.at(next) ?? null;
    if (cursor && isComparing) {
      setSecond(next === cursor.position ? null : { position: next, row });
    } else {
      setCursor({ position: next, row, isOpen: !!cursor?.isOpen });
      setSecond(null);
    }
    reveal(next);
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Escape' && cursor?.isOpen) {
      event.stopPropagation();
      setCursor({ ...cursor, isOpen: false });
      return;
    }
    if (event.key === 'Enter' && cursor) {
      event.preventDefault();
      setCursor({ ...cursor, isOpen: !cursor.isOpen });
      return;
    }
    const step = { ArrowDown: -1, ArrowUp: 1, PageDown: -10, PageUp: 10 }[event.key];
    const end = { Home: total - 1, End: data?.base ?? 0 }[event.key];
    if (step === undefined && end === undefined) return;
    event.preventDefault();
    const from = (event.shiftKey && second) || cursor;
    // Pointing at nothing yet, the first arrow picks the newest message.
    moveTo(end ?? (from ? from.position + (step ?? 0) : total - 1), event.shiftKey);
  };

  const click = (position: number, row: MessageRow, isShift: boolean) => {
    if (isShift && current) {
      setSecond({ position, row });
      return;
    }
    const isSame = cursor?.position === position && cursor.isOpen;
    setCursor({ position, row, isOpen: !isSame });
    setSecond(null);
  };

  return {
    cursor,
    second,
    /** The message pointed at. */
    current,
    /** The message compared with it for time. */
    compared,
    /** The pointed message was dropped from the store. */
    isGone,
    keyDown,
    click,
    close: () => cursor && setCursor({ ...cursor, isOpen: false }),
    stopComparing: () => setSecond(null),
  };
}
