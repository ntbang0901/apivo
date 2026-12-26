import { create } from 'zustand';
import { currentWorkspace } from '@/engine/client';

/** Nơi giữ của một giá trị thử, đặt cạnh ID của môi trường và collection. */
export const TRIAL = 'trial';

type Values = Record<string, string>;

/** Chỉ nằm trong bộ nhớ của cửa sổ này: tắt app là mất, và không bao giờ vào file. */
const useStore = create<{ own: Record<string, Values> }>(() => ({ own: {} }));
const NONE: Values = {};

const key = () => currentWorkspace() ?? '';

/** Giá trị thử của các biến chưa khai báo ở đâu. */
export const useTrials = (): Values => useStore(({ own }) => own[key()] ?? NONE);
export const trials = (): Values => useStore.getState().own[key()] ?? NONE;

/** `null` là thôi dùng thử. */
export function setTrial(name: string, value: string | null): void {
  const { [name]: _, ...rest } = trials();
  const next = value === null ? rest : { ...rest, [name]: value };
  useStore.setState(({ own }) => ({ own: { ...own, [key()]: next } }));
}
