import type { VaultAsk } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { openDialog } from '@/ui/dialogs';
import { ScriptAsk } from './ScriptAsk';
import { askToUnlock, stopAsking } from './unlock';

type AboutScript = Extract<VaultAsk['about'], { type: 'script' }>;

/** Những lần gửi đang đứng đợi két mở. */
const locked = new Set<number>();
/** Câu hỏi của script, trả lời xong câu này mới tới câu sau. */
let scripts: { id: number; about: AboutScript }[] = [];
let shown: { id: number; close: () => void } | null = null;

const answer = (id: number, answer: 'once' | 'always' | 'deny') =>
  call('vault.answer', { id, answer }).catch(() => {});

function take({ id, about }: VaultAsk): void {
  if (about.type === 'unlock') return void waitToUnlock(id, about.name);
  if (shown?.id === id || scripts.some((one) => one.id === id)) return;
  scripts.push({ id, about });
  showNext();
}

async function waitToUnlock(id: number, name: string): Promise<void> {
  if (locked.has(id)) return;
  locked.add(id);
  const opened = await askToUnlock(name);
  // Thường thì phần ruột đã tự cho đi tiếp. Két mở ra đúng lúc câu hỏi đang trên đường tới đây thì
  // không ai trả lời thay, nên vẫn phải trả lời.
  if (locked.delete(id)) await answer(id, opened ? 'once' : 'deny');
}

function showNext(): void {
  const [next, ...rest] = scripts;
  if (shown || !next) return;
  scripts = rest;
  const { id, about } = next;
  let isAnswered = true;
  void openDialog<'once' | 'always' | 'deny'>((close) => {
    shown = {
      id,
      close: () => {
        isAnswered = false;
        close();
      },
    };
    return <ScriptAsk about={about} close={close} />;
  }).then((chosen) => {
    shown = null;
    if (isAnswered) void answer(id, chosen ?? 'deny');
    showNext();
  });
}

function drop(id: number): void {
  scripts = scripts.filter((one) => one.id !== id);
  if (shown?.id === id) shown.close();
  if (locked.delete(id) && locked.size === 0) stopAsking();
}

async function readAsks(): Promise<void> {
  const asks = await call('vault.asks').catch(() => []);
  for (const ask of asks ?? []) take(ask);
}

/** Phải gọi trước khi có lần gửi nào, nếu không câu hỏi tới mà không ai nghe. */
export function listenForAsks(): void {
  onEngine('vaultAsked', ({ ask }) => take(ask));
  onEngine('vaultAskClosed', ({ id }) => drop(id));
  onEngine('resync', () => void readAsks());
  useSession.subscribe(({ workspace }, before) => {
    if (workspace?.id === before.workspace?.id) return;
    // Câu hỏi của workspace cũ thì chính nó tự rút lại, ở đây chỉ cất hộp thoại đi.
    scripts = [];
    shown?.close();
    if (locked.size > 0) {
      locked.clear();
      stopAsking();
    }
    if (workspace) void readAsks();
  });
}
