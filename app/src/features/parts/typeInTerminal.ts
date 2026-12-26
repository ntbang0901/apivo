import { create } from 'zustand';
import { showArea } from '@/shell/areas';

/** Lệnh đang chờ được gõ vào terminal. */
export const useTyping = create<{ command: string }>(() => ({ command: '' }));

/** Mở terminal với lệnh đã gõ sẵn. Người dùng xem lại rồi tự bấm Enter. */
export function typeInTerminal(command: string): void {
  showArea('drawer', 'terminal');
  // Lệnh ngắt dòng bằng dấu \ được nối lại, để không shell nào chạy nửa đầu của nó.
  useTyping.setState({ command: command.replace(/\s*\\\r?\n\s*/g, ' ').trim() });
}
