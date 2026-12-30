import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';
import { readAgents } from './agentState';

/** `false` when it failed and the reason was reported. */
export async function undoTurn(turn: number): Promise<boolean> {
  try {
    const { undone, needsChoice } = await call('agent.undo', { turn });
    // The turn itself says what is left to choose, right where the buttons are.
    if (!needsChoice.length) {
      toast(t('Undid {count} {count:change|changes}.', { count: undone }), { kind: 'ok' });
    }
    return true;
  } catch (error) {
    toastError(t("Couldn't undo the turn"), error);
    return false;
  } finally {
    await readAgents();
  }
}
