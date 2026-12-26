import { useEffect, useState } from 'react';
import type { PageTheme } from '@/engine/api';
import { isDarkTheme } from '@/state/settings';

function read(): PageTheme {
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => style.getPropertyValue(name).trim();
  return {
    dark: isDarkTheme(),
    background: color('--surface'),
    surface: color('--surface-2'),
    text: color('--text'),
    border: color('--border'),
    accent: color('--accent'),
  };
}

/** Màu đang dùng của app, đọc lại khi đổi sáng tối hay màu của workspace. */
export function usePageTheme(): PageTheme {
  const [theme, setTheme] = useState(read);
  useEffect(() => {
    const update = () =>
      setTheme((old) => {
        const next = read();
        return JSON.stringify(next) === JSON.stringify(old) ? old : next;
      });
    const watcher = new MutationObserver(update);
    watcher.observe(document.documentElement, { attributes: true });
    // Màu của workspace nằm trong một thẻ `<style>` ở đầu trang.
    watcher.observe(document.head, { childList: true, subtree: true, characterData: true });
    update();
    return () => watcher.disconnect();
  }, []);
  return theme;
}
