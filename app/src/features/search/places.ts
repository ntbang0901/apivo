import { AUTH_KINDS } from '@/features/parts/authKinds';
import { t } from '@/i18n';
import type { SearchPlaceInfo } from '@/shell/registry';

type Hit = Parameters<SearchPlaceInfo['describe']>[0];

/** Ô nào của một dòng trong bảng. Giá trị là chỗ hay gặp nhất nên không cần nói. */
function cell(pointer: string): string[] {
  const last = pointer.split('/').at(-1);
  const names: Record<string, string> = {
    name: t('tên'),
    description: t('mô tả'),
    contentType: 'Content-Type',
    fileName: t('tên file'),
  };
  const name = names[last ?? ''];
  return name ? [name] : [];
}

const lineOf = ({ line }: Hit) => (line === null ? [] : [t('dòng {line}', { line })]);

function body(hit: Hit): string[] {
  const [, part] = hit.pointer.split('/');
  if (part === 'savedBodies') {
    return [t('Body đã lưu'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
  }
  if (part === 'views') return ['View', ...hit.names, ...lineOf(hit)];
  if (hit.pointer.endsWith('/variables')) return [t('Biến của truy vấn'), ...lineOf(hit)];
  if (part === 'message' || part === 'messages') {
    return [t('Tin'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
  }
  return ['Body', ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
}

function example(hit: Hit): string[] {
  const [, , , side, part, , inner] = hit.pointer.split('/');
  const head = [t('Ví dụ'), ...hit.names];
  if (!part) return [...head, ...cell(hit.pointer)];
  const parts: Record<string, string> = {
    url: t('Địa chỉ'),
    headers: 'Header',
    params: 'Param',
    pathParams: 'Param',
    body: side === 'request' ? t('Body gửi đi') : 'Body',
  };
  const about = parts[part];
  return [...head, ...(about ? [about] : []), ...(inner ? cell(hit.pointer) : []), ...lineOf(hit)];
}

function authParam({ pointer, names }: Hit): string[] {
  const key = pointer.split('/')[2];
  const known = AUTH_KINDS.flatMap(({ params }) => params).find((param) => param.key === key);
  return known ? [known.label()] : names;
}

export const searchPlaces: SearchPlaceInfo[] = [
  { id: 'name', title: () => t('Tên'), order: 10, describe: () => [t('Tên')] },
  {
    id: 'address',
    title: () => t('Địa chỉ'),
    order: 20,
    describe: ({ pointer }) =>
      pointer.startsWith('/settings/proxy/') ? [t('Proxy riêng')] : [t('Địa chỉ')],
  },
  {
    id: 'params',
    title: () => 'Params',
    order: 30,
    describe: (hit) => ['Param', ...hit.names, ...cell(hit.pointer)],
  },
  {
    id: 'headers',
    title: () => 'Headers',
    order: 40,
    describe: (hit) => ['Header', ...hit.names, ...cell(hit.pointer)],
  },
  { id: 'body', title: () => 'Body', order: 50, describe: body },
  {
    id: 'scripts',
    title: () => 'Scripts',
    order: 60,
    describe: (hit) => [
      hit.pointer.endsWith('/beforeRequest') ? t('Script trước khi gửi') : t('Script sau response'),
      ...lineOf(hit),
    ],
  },
  {
    id: 'auth',
    title: () => t('Xác thực'),
    order: 70,
    describe: (hit) => [t('Xác thực'), ...authParam(hit)],
  },
  {
    id: 'variables',
    title: () => t('Biến'),
    order: 80,
    describe: (hit) => [t('Biến'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)],
  },
  {
    id: 'docs',
    title: () => t('Tài liệu'),
    order: 90,
    describe: (hit) => [t('Tài liệu'), ...lineOf(hit)],
  },
  { id: 'tags', title: () => t('Nhãn'), order: 100, describe: () => [t('Nhãn')] },
  { id: 'examples', title: () => t('Ví dụ'), order: 110, describe: example },
];
