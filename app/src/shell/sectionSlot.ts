import { createContext } from 'react';

/**
 * Danh sách nằm trong một mục gập thì không vẽ tiêu đề riêng: nút của nó lên đầu mục. `undefined` là
 * không nằm trong mục gập nào.
 */
export const SectionSlot = createContext<HTMLElement | null | undefined>(undefined);
