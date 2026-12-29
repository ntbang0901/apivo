import { errorMessage } from '@/engine/client';
import { showArea } from '@/shell/areas';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { rememberFocus } from './focus';
import { activeTerminal, openTerminals, startTerminal, useTerminals } from './sessions';

const isInside = () => !!document.activeElement?.closest('[data-terminal]');

/** The scratch area has no terminal; the panel only says why. */
const isScratch = () => useSession.getState().workspace?.scratch === true;

/** Opens the panel and focuses it. From inside the terminal it closes the panel. */
export async function toggleTerminal(): Promise<void> {
  if (recall('drawer', null) === 'terminal' && isInside()) {
    showArea('drawer', null);
    return;
  }
  rememberFocus();
  showArea('drawer', 'terminal');
  if (isScratch()) return;
  await openTerminals();
  activeTerminal()?.screen.focus();
}

export async function newTerminal(): Promise<void> {
  if (!isInside()) rememberFocus();
  const isFirst = !useTerminals.getState().sessions.length;
  useTerminals.setState({ problem: null });
  showArea('drawer', 'terminal');
  if (isScratch()) return;
  await openTerminals();
  if (useTerminals.getState().problem) return;
  // Opening the panel the first time already creates a terminal.
  if (!isFirst || !activeTerminal()?.startedAt) {
    try {
      await startTerminal();
    } catch (error) {
      useTerminals.setState({ problem: errorMessage(error) });
    }
  }
  activeTerminal()?.screen.focus();
}
