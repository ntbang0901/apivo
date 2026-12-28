/**
 * Biến CSS của mọi theme. Chạy lúc build (xem `vite.config.ts`), nên màu có sẵn ngay lần vẽ đầu và
 * đổi theme chỉ là đổi `data-theme`.
 */

/** Theme của người chưa chọn gì, và chỗ thay cho tên theme mà bản này không có. */
export const DEFAULT_THEMES: Record<'light' | 'dark', string> = {
  light: 'ember-light',
  dark: 'ember-dark',
};

/** Biến màu theme nào cũng phải có, đủ và đúng. Thiếu một biến là chỗ dùng nó mất màu. */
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
  // Nền theo trạng thái: đang rê, đang chọn, đang bấm.
  ...['hover', 'selected', 'selected-hover', 'button', 'button-hover', 'accent-fill-active'],
  ...['highlight', 'on-highlight', 'danger-fill', 'on-danger-fill', 'unsaved', 'ok-dot'],
  // Màu chuỗi và cờ trong khung mã của request.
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
 * Trang chưa có `data-theme` thì mặc theme mặc định theo chế độ của máy. Bộ chọn của phần tăng tương
 * phản phải mạnh bằng bộ chọn thường, nếu không màu của theme đè lại nó.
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
