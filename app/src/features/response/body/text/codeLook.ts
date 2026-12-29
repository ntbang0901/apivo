import type { CSSProperties } from 'react';
import { useSettings } from '@/state/settings';

/** The font and size the user chose for text panes, set on the wrapping element. */
export function useCodeLook(): CSSProperties {
  const { fontSize, fontFamily } = useSettings((state) => state.editor);
  return {
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  } as CSSProperties;
}
