import { useEffect, useState } from 'react';
import type { PageTheme } from '@/engine/api';
import { onRepaint, wornTheme } from '@/styles/look';

function read(): PageTheme {
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => style.getPropertyValue(name).trim();
  return {
    dark: wornTheme().kind === 'dark',
    background: color('--surface'),
    surface: color('--surface-2'),
    text: color('--text'),
    border: color('--border'),
    accent: color('--accent'),
  };
}

/** Màu đang dùng của app, đọc lại khi đổi theme hay đổi màu của workspace. */
export function usePageTheme(): PageTheme {
  const [theme, setTheme] = useState(read);
  useEffect(() => {
    const update = () =>
      setTheme((old) => {
        const next = read();
        return JSON.stringify(next) === JSON.stringify(old) ? old : next;
      });
    update();
    // Xem thử theme thì không dựng lại trang, vì người dùng sẽ mất chỗ đang xem trong đó.
    return onRepaint((isPreview) => {
      if (!isPreview) update();
    });
  }, []);
  return theme;
}
