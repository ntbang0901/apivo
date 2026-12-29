/**
 * CSS variables of every theme. Run at build time (see `vite.config.ts`), so colors are there at first paint
 * and changing theme only changes `data-theme`.
 */

/** The theme of someone who chose nothing, and the stand-in for a theme name this version lacks. */
export const DEFAULT_THEMES: Record<'light' | 'dark', string> = {
  light: 'ember-light',
  dark: 'ember-dark',
};

/** Color variables every theme must have, complete and right. A missing one leaves its use colorless. */
export const THEME_VARIABLES = [
  ...['bg', 'surface', 'surface-2', 'surface-3', 'border', 'border-strong'],
  ...['text', 'text-2', 'text-3'],
  ...['accent', 'accent-hover', 'accent-soft', 'on-accent'],
  ...['accent-fill', 'accent-fill-hover', 'on-accent-fill', 'focus', 'selection'],
  ...['ok', 'warn', 'error', 'info'].flatMap((kind) => [kind, `${kind}-soft`]),
  ...['get', 'post', 'put', 'patch', 'delete', 'head', 'options'].map((name) => `method-${name}`),
  ...['key', 'string', 'number', 'atom', 'keyword', 'comment', 'tag', 'attribute'].map(
    (name) => `syntax-${name}`,
  ),
  ...['shadow-1', 'shadow-2', 'shadow-3', 'scrim', 'stamp-red', 'stamp-blue'],
  // State backgrounds: hover, selected, pressed.
  ...['hover', 'selected', 'selected-hover', 'button', 'button-hover', 'accent-fill-active'],
  ...['highlight', 'on-highlight', 'danger-fill', 'on-danger-fill', 'unsaved', 'ok-dot'],
  // Colors of strings and flags in the request's code pane.
  ...['code-string', 'code-flag'],
];

interface Source {
  id: string;
  kind: 'light' | 'dark';
  colors: Record<string, string>;
  moreContrast: Record<string, string>;
}

const variables = (colors: Record<string, string>) =>
  Object.entries(colors)
    .map(([name, value]) => `  --${name}: ${value};`)
    .join('\n');

const rule = (selector: string, lines: string) => `${selector} {\n${lines}\n}`;

/**
 * A page without `data-theme` wears the default for the machine's mode. The contrast selector has to be as
 * strong as the plain one, or the theme's colors override it.
 */
export function themeCss(themes: Source[]): string {
  const { light, dark } = DEFAULT_THEMES;
  const byId = (id: string) => themes.find((theme) => theme.id === id) as Source;
  const selector = (id: string) =>
    id === light ? `:root,\n:root[data-theme='${id}']` : `:root[data-theme='${id}']`;
  const colors = (theme: Source) => `  color-scheme: ${theme.kind};\n${variables(theme.colors)}`;
  const unset = ':root:not([data-theme])';
  return [
    ...themes.map((theme) => rule(selector(theme.id), colors(theme))),
    `@media (prefers-color-scheme: dark) {\n${rule(unset, colors(byId(dark)))}\n}`,
    `@media (prefers-contrast: more) {\n${themes
      .map((theme) => rule(selector(theme.id), variables(theme.moreContrast)))
      .join('\n')}\n}`,
    `@media (prefers-contrast: more) and (prefers-color-scheme: dark) {\n${rule(
      unset,
      variables(byId(dark).moreContrast),
    )}\n}`,
  ].join('\n\n');
}
