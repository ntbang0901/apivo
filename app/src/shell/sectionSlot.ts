import { createContext } from 'react';

/**
 * A list inside a collapsible section draws no title of its own: its buttons go to the section header.
 * `undefined` means not inside one.
 */
export const SectionSlot = createContext<HTMLElement | null | undefined>(undefined);
