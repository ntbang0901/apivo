import { create } from 'zustand';
import { currentWorkspace } from '@/engine/client';

/** The holder of a trial value, alongside environment and collection IDs. */
export const TRIAL = 'trial';

type Values = Record<string, string>;

/** Only in this window's memory: lost on quitting, and never in a file. */
const useStore = create<{ own: Record<string, Values> }>(() => ({ own: {} }));
const NONE: Values = {};

const key = () => currentWorkspace() ?? '';

/** Trial values of variables declared nowhere. */
export const useTrials = (): Values => useStore(({ own }) => own[key()] ?? NONE);
export const trials = (): Values => useStore.getState().own[key()] ?? NONE;

/** `null` stops the trial. */
export function setTrial(name: string, value: string | null): void {
  const { [name]: _, ...rest } = trials();
  const next = value === null ? rest : { ...rest, [name]: value };
  useStore.setState(({ own }) => ({ own: { ...own, [key()]: next } }));
}
