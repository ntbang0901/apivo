import type { Ask } from '@/engine/api';
import { answerAsk, presentAsks } from '@/state/asks';
import { openDialog } from '@/ui/dialogs';
import { type Allowed, ScriptAsk } from './ScriptAsk';
import { askToUnlock, stopAsking } from './unlock';

/** Những lần gửi đang đứng đợi két mở. */
const locked = new Set<number>();
/** Câu hỏi của script, trả lời xong câu này mới tới câu sau. */
let scripts: Ask[] = [];
let shown: { id: number; close: () => void } | null = null;

async function waitToUnlock({ id, run, about }: Ask): Promise<void> {
  if (about.type !== 'unlock' || locked.has(id)) return;
  locked.add(id);
  const opened = await askToUnlock(about.name, run !== null);
  if (opened === 'later') {
    locked.delete(id);
    return;
  }
  // Thường thì phần ruột đã tự cho đi tiếp. Két mở ra đúng lúc câu hỏi đang trên đường tới đây thì
  // không ai trả lời thay, nên vẫn phải trả lời.
  if (locked.delete(id)) await answerAsk(id, opened ? 'once' : 'deny');
}

function showNext(): void {
  const [next, ...rest] = scripts;
  if (shown || next?.about.type !== 'script') return;
  scripts = rest;
  const { id, run, about } = next;
  let isWithdrawn = false;
  void openDialog<Allowed | 'later'>((close) => {
    shown = {
      id,
      close: () => {
        isWithdrawn = true;
        close();
      },
    };
    const later = run === null ? undefined : () => close('later');
    return <ScriptAsk about={about} close={close} later={later} />;
  }).then((chosen) => {
    shown = null;
    if (!isWithdrawn && chosen !== 'later') void answerAsk(id, chosen ?? 'deny');
    showNext();
  });
}

/** Phải gọi trước khi có lần gửi nào, nếu không câu hỏi tới mà không ai nghe. */
export function listenForAsks(): void {
  presentAsks('unlock', {
    show: (ask) => void waitToUnlock(ask),
    hide: (id) => {
      if (locked.delete(id) && locked.size === 0) stopAsking();
    },
  });
  presentAsks('script', {
    show: (ask) => {
      if (shown?.id === ask.id || scripts.some(({ id }) => id === ask.id)) return;
      scripts.push(ask);
      showNext();
    },
    hide: (id) => {
      scripts = scripts.filter((one) => one.id !== id);
      if (shown?.id === id) shown.close();
    },
  });
}
