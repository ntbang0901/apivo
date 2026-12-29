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

/** The app's current colors, read again when the theme or workspace color changes. */
export function usePageTheme(): PageTheme {
  const [theme, setTheme] = useState(read);
  useEffect(() => {
    const update = () =>
      setTheme((old) => {
        const next = read();
        return JSON.stringify(next) === JSON.stringify(old) ? old : next;
      });
    update();
    // Previewing a theme does not rebuild the page, since the user would lose their place in it.
    return onRepaint((isPreview) => {
      if (!isPreview) update();
    });
  }, []);
  return theme;
}
