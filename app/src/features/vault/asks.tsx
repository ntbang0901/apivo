import type { Ask } from '@/engine/api';
import { askInTurn } from '@/features/parts/askInTurn';
import { answerAsk, presentAsks } from '@/state/asks';
import { ScriptAsk } from './ScriptAsk';
import { askToUnlock, stopAsking } from './unlock';

/** The sends waiting for the vault to open. */
const locked = new Set<number>();

async function waitToUnlock({ id, run, about }: Ask): Promise<void> {
  if (about.type !== 'unlock' || locked.has(id)) return;
  locked.add(id);
  const opened = await askToUnlock(about.name, run !== null);
  if (opened === 'later') {
    locked.delete(id);
    return;
  }
  // The engine usually lets them go itself. If the vault opens while the question is on its way, nobody
  // answers for it, so it still has to be answered.
  if (locked.delete(id)) await answerAsk(id, opened ? 'once' : 'deny');
}

/** Must be called before any send, or questions arrive with nobody listening. */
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
