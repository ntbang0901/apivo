import type { Ask } from '@/engine/api';
import { askInTurn } from '@/features/parts/askInTurn';
import { answerAsk, presentAsks } from '@/state/asks';
import { ScriptAsk } from './ScriptAsk';
import { askToUnlock, stopAsking } from './unlock';

/** Những lần gửi đang đứng đợi két mở. */
const locked = new Set<number>();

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

/** Phải gọi trước khi có lần gửi nào, nếu không câu hỏi tới mà không ai nghe. */
export function listenForAsks(): void {
  presentAsks('unlock', {
    show: (ask) => void waitToUnlock(ask),
    hide: (id) => {
      if (locked.delete(id) && locked.size === 0) stopAsking();
    },
  });
  askInTurn('script', ({ run, about }, reply) => {
    if (about.type !== 'script') return null;
    const later = run === null ? undefined : () => reply('later');
    return <ScriptAsk about={about} close={reply} later={later} />;
  });
}
