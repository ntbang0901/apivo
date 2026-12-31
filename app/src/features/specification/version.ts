import { create } from 'zustand';
import { onEngine } from '@/state/events';

/** Counts reasons to look at a linked file again: it may have been edited elsewhere. */
export const useVersion = create<{ version: number }>(() => ({ version: 0 }));

const bump = () => useVersion.setState(({ version }) => ({ version: version + 1 }));

onEngine('itemsChanged', bump);
onEngine('resync', bump);
if (typeof window !== 'undefined') window.addEventListener('focus', bump);
