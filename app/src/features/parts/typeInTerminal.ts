import { create } from 'zustand';
import { showArea } from '@/shell/areas';

/** The command waiting to be typed into the terminal. */
export const useTyping = create<{ command: string }>(() => ({ command: '' }));

/** Opens the terminal with the command prefilled. The user reviews it and presses Enter. */
export function typeInTerminal(command: string): void {
  showArea('drawer', 'terminal');
  // A command broken with \ is joined, so no shell runs only its first half.
  useTyping.setState({ command: command.replace(/\s*\\\r?\n\s*/g, ' ').trim() });
}
