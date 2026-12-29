import { create } from 'zustand';

/**
 * The text of the sidebar's shared filter box. The tree draws the box while whatever section is open filters
 * by it, so the text lives here.
 */
export const useSidebarQuery = create<{ query: string }>(() => ({ query: '' }));
