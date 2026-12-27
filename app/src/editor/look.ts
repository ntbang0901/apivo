import type { CSSProperties } from 'react';
import type { EditorSettings } from '@/engine/api';

/** Cỡ và phông chữ mà `editorTheme` đọc, theo cài đặt soạn thảo của người dùng. */
export const codeLook = ({ fontSize, fontFamily }: EditorSettings): CSSProperties =>
  ({
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  }) as CSSProperties;
