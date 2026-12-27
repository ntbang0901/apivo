import type { CSSProperties } from 'react';
import { useSettings } from '@/state/settings';

/** Phông và cỡ chữ người dùng chọn cho khung chữ, đặt ở phần tử bọc ngoài nó. */
export function useCodeLook(): CSSProperties {
  const { fontSize, fontFamily } = useSettings((state) => state.editor);
  return {
    '--code-size': `${fontSize}px`,
    '--code-font': fontFamily
      ? `${JSON.stringify(fontFamily)}, var(--font-mono)`
      : 'var(--font-mono)',
  } as CSSProperties;
}
