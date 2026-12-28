import { useLayoutEffect } from 'react';
import { create } from 'zustand';

/**
 * Mục đang mở trong khung của từng tab. Mục vừa dùng ở tab khác là mặc định cho tab mới; tab đã hiện ra
 * rồi thì giữ mục của mình. Chuỗi rỗng là tab giữ mục mặc định của khung.
 */
const useSections = create<{ own: Record<string, string>; last: Record<string, string> }>(() => ({
  own: {},
  last: {},
}));

export function useSection(
  kind: string,
  id: string,
  initial: string,
): [string, (section: string) => void] {
  const key = `${kind} ${id}`;
  const current = useSections(({ own, last }) => own[key] ?? last[kind] ?? '') || initial;
  useLayoutEffect(() => {
    const { own, last } = useSections.getState();
    if (own[key] === undefined) {
      useSections.setState({ own: { ...own, [key]: last[kind] ?? '' } });
    }
  }, [key, kind]);
  return [current, (section) => showSection(kind, id, section)];
}

/** Mục đang mở, hoặc sẽ mở, của một khung. `undefined` là chưa ai chọn mục nào. */
export function openSection(kind: string, id: string): string | undefined {
  const { own, last } = useSections.getState();
  return (own[`${kind} ${id}`] ?? last[kind]) || undefined;
}

export function showSection(kind: string, id: string, section: string): void {
  useSections.setState(({ own, last }) => ({
    own: { ...own, [`${kind} ${id}`]: section },
    last: { ...last, [kind]: section },
  }));
}
