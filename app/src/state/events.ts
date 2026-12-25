import type { AppEvent, Envelope } from '@/engine/api';

type Kind = AppEvent['type'];
type Handler<K extends Kind> = (event: Extract<AppEvent, { type: K }>) => void;

const handlers = new Map<Kind, Set<(event: AppEvent) => void>>();

/** Nghe tin từ phần ruột của app. Trả về hàm ngừng nghe. */
export function onEngine<K extends Kind>(kind: K, handler: Handler<K>): () => void {
  const known = handlers.get(kind) ?? new Set();
  handlers.set(kind, known);
  known.add(handler as (event: AppEvent) => void);
  return () => known.delete(handler as (event: AppEvent) => void);
}

/** Bỏ qua chuyện của workspace khác đang mở ở cửa sổ khác. */
export function dispatch({ workspace, event }: Envelope, current: string | null): void {
  if (workspace !== null && workspace !== current) return;
  for (const handler of handlers.get(event.type) ?? []) handler(event);
}
