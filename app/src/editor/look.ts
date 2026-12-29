import type { CSSProperties } from 'react';
import type { EditorSettings } from '@/engine/api';

/** The font size and family `editorTheme` reads, from the user's editor settings. */
export const codeLook = ({ fontSize, fontFamily }: EditorSettings): CSSProperties =>
  ({
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  }) as CSSProperties;
