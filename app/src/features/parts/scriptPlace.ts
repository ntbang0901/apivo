import { create } from 'zustand';
import type { ScriptPhase } from '@/engine/api';
import { remember } from '@/state/memory';
import { showSection } from '@/state/sections';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';

interface Place {
  id: string;
  phase: ScriptPhase;
  /** Tính từ 1. */
  line: number;
}

/** Chỗ mà khung script sắp đưa con trỏ tới. */
export const useScriptPlace = create<{ place: Place | null }>(() => ({ place: null }));

export const PHASE_KEY = 'script phase';

interface Target {
  /** Nơi chứa script, theo báo cáo của phần ruột. */
  owner: string | null;
  phase: ScriptPhase;
  line: number | null;
}

/** Mở đúng dòng trong script. `request` là request đã chạy script đó. */
export function showScript(request: string, { owner, phase, line }: Target): void {
  // Request chưa lưu thì phần ruột đặt cho nó một ID riêng, không có trong cây.
  const node = nodeOf(owner);
  const id = node?.id ?? request;
  remember(PHASE_KEY, phase, 'app');
  showSection(!node || node.kind === 'request' ? 'request' : 'group', id, 'scripts');
  if (node) openItem(id);
  if (line) useScriptPlace.setState({ place: { id, phase, line } });
}
