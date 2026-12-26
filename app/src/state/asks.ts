import { create } from 'zustand';
import type { Ask, AskAbout, AskAnswer } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from './events';
import { useSession } from './session';

/** Nơi hiện một loại câu hỏi mà phần ruột đang chờ trả lời. */
export interface Presenter {
  /** Câu đang hiện hay đang xếp hàng thì không làm gì. Câu đã tạm cất thì hiện lại. */
  show: (ask: Ask) => void;
  /** Câu này đã có trả lời hoặc không còn ai đợi: cất đi, không trả lời thay. */
  hide: (id: number) => void;
}

const presenters = new Map<AskAbout['type'], Presenter>();

export const presentAsks = (type: AskAbout['type'], presenter: Presenter): void => {
  presenters.set(type, presenter);
};

/** Mọi câu đang đợi ở workspace này, kể cả câu người dùng đã tạm cất. */
export const useAsks = create<{ list: Ask[] }>(() => ({ list: [] }));

export const answerAsk = (id: number, answer: AskAnswer): Promise<unknown> =>
  // Lần gửi đã bị hủy thì không còn gì để trả lời.
  call('asks.answer', { id, answer }).catch(() => {});

export function showAsks(asks: Ask[]): void {
  for (const ask of asks) presenters.get(ask.about.type)?.show(ask);
}

function take(ask: Ask): void {
  useAsks.setState(({ list }) => ({ list: [...list.filter(({ id }) => id !== ask.id), ask] }));
  showAsks([ask]);
}

function drop(id: number): void {
  const ask = useAsks.getState().list.find((one) => one.id === id);
  useAsks.setState(({ list }) => ({ list: list.filter((one) => one.id !== id) }));
  if (ask) presenters.get(ask.about.type)?.hide(id);
}

/** Cho cửa sổ vừa mở hoặc vừa tải lại. */
async function read(): Promise<void> {
  const asks = await call('asks.list').catch(() => []);
  for (const ask of asks ?? []) take(ask);
}

onEngine('asked', ({ ask }) => take(ask));
onEngine('askClosed', ({ id }) => drop(id));
onEngine('resync', () => void read());

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  // Câu hỏi của workspace cũ thì chính nó tự rút lại, ở đây chỉ cất hộp thoại đi.
  for (const { id } of useAsks.getState().list) drop(id);
  if (workspace) void read();
});
