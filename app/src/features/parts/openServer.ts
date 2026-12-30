import { openTab } from '@/state/tabs';

/** Opens the tab that looks after one server, or goes to it. */
export const openServer = (id: string): void => openTab({ type: 'server', id });
