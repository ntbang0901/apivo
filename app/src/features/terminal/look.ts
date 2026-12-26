import type { ISearchOptions } from '@xterm/addon-search';
import type { ITerminalOptions } from '@xterm/xterm';
import { useSettings } from '@/state/settings';

function tokens(): (name: string) => string {
  const style = getComputedStyle(document.documentElement);
  return (name) => style.getPropertyValue(`--${name}`).trim();
}

/** Màu và cỡ chữ lấy theo app và theo cài đặt của khung soạn. */
export function look(): ITerminalOptions {
  const token = tokens();
  const { fontFamily, fontSize } = useSettings.getState().editor;
  const mono = token('font-mono');
  const colors = {
    black: token('surface-3'),
    red: token('error'),
    green: token('ok'),
    yellow: token('warn'),
    blue: token('info'),
    magenta: token('method-patch'),
    cyan: token('method-head'),
    white: token('text-2'),
  };
  return {
    fontFamily: fontFamily ? `${JSON.stringify(fontFamily)}, ${mono}` : mono,
    fontSize,
    theme: {
      background: token('surface'),
      foreground: token('text'),
      cursor: token('accent'),
      cursorAccent: token('surface'),
      selectionBackground: token('selection'),
      ...colors,
      brightBlack: token('text-3'),
      brightRed: colors.red,
      brightGreen: colors.green,
      brightYellow: colors.yellow,
      brightBlue: colors.blue,
      brightMagenta: colors.magenta,
      brightCyan: colors.cyan,
      brightWhite: token('text'),
    },
  };
}

export function findMarks(): ISearchOptions {
  const token = tokens();
  return {
    decorations: {
      matchBackground: token('selection'),
      matchOverviewRuler: token('accent'),
      activeMatchBackground: token('accent-soft'),
      activeMatchBorder: token('accent'),
      activeMatchColorOverviewRuler: token('accent'),
    },
  };
}

const followers = new Set<() => void>();
const tellAll = () => {
  for (const follower of followers) follower();
};
useSettings.subscribe(tellAll);
new MutationObserver(tellAll).observe(document.documentElement, {
  attributes: true,
  attributeFilter: ['data-theme'],
});

/** Gọi `follower` mỗi khi màu hay cỡ chữ của app đổi. */
export function onLookChange(follower: () => void): () => void {
  followers.add(follower);
  return () => followers.delete(follower);
}
