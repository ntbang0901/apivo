import { errorMessage } from '@/engine/client';
import { showArea } from '@/shell/areas';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { rememberFocus } from './focus';
import { activeTerminal, openTerminals, startTerminal, useTerminals } from './sessions';

const isInside = () => !!document.activeElement?.closest('[data-terminal]');

/** Khu nháp không có terminal, khung chỉ nói vì sao. */
const isScratch = () => useSession.getState().workspace?.scratch === true;

/** Mở khung và đưa con trỏ vào. Đang ở trong terminal thì đóng khung lại. */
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
  // Mở khung lần đầu thì đã tự có một terminal mới.
  if (!isFirst || !activeTerminal()?.startedAt) {
    try {
      await startTerminal();
    } catch (error) {
      useTerminals.setState({ problem: errorMessage(error) });
    }
  }
  activeTerminal()?.screen.focus();
}
