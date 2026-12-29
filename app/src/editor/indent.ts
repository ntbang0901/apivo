import type { EditorSettings } from '@/engine/api';

/** The indent of each level, from the editor setting. */
export const indentOf = ({
  useTabs,
  indent,
}: Pick<EditorSettings, 'useTabs' | 'indent'>): string => (useTabs ? '\t' : ' '.repeat(indent));
