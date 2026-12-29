import { AUTH_KINDS } from '@/features/parts/authKinds';
import { t } from '@/i18n';
import type { SearchPlaceInfo } from '@/shell/registry';

type Hit = Parameters<SearchPlaceInfo['describe']>[0];

/** Which cell of a table row. The value is the most common place so it is not said. */
function cell(pointer: string): string[] {
  const last = pointer.split('/').at(-1);
  const names: Record<string, string> = {
    name: t('name'),
    description: t('description'),
    contentType: 'Content-Type',
    fileName: t('file name'),
  };
  const name = names[last ?? ''];
  return name ? [name] : [];
}

const lineOf = ({ line }: Hit) => (line === null ? [] : [t('line {line}', { line })]);

function body(hit: Hit): string[] {
  const [, part] = hit.pointer.split('/');
  if (part === 'savedBodies') {
    return [t('Saved bodies'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
  }
  if (part === 'views') return ['View', ...hit.names, ...lineOf(hit)];
  if (hit.pointer.endsWith('/variables')) return [t('Query variables'), ...lineOf(hit)];
  if (part === 'message' || part === 'messages') {
    return [t('Message'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
  }
  return ['Body', ...hit.names, ...cell(hit.pointer), ...lineOf(hit)];
}

function example(hit: Hit): string[] {
  const [, , , side, part, , inner] = hit.pointer.split('/');
  const head = [t('Example'), ...hit.names];
  if (!part) return [...head, ...cell(hit.pointer)];
  const parts: Record<string, string> = {
    url: t('URL'),
    headers: 'Header',
    params: 'Param',
    pathParams: 'Param',
    body: side === 'request' ? t('Request body') : 'Body',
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
  { id: 'name', title: () => t('Name'), order: 10, describe: () => [t('Name')] },
  {
    id: 'address',
    title: () => t('URL'),
    order: 20,
    describe: ({ pointer }) =>
      pointer.startsWith('/settings/proxy/') ? [t('Own proxy')] : [t('URL')],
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
      hit.pointer.endsWith('/beforeRequest') ? t('Pre-request script') : t('Post-response script'),
      ...lineOf(hit),
    ],
  },
  {
    id: 'auth',
    title: () => t('Authorization'),
    order: 70,
    describe: (hit) => [t('Authorization'), ...authParam(hit)],
  },
  {
    id: 'variables',
    title: () => t('Variables'),
    order: 80,
    describe: (hit) => [t('Variables'), ...hit.names, ...cell(hit.pointer), ...lineOf(hit)],
  },
  {
    id: 'docs',
    title: () => t('Docs'),
    order: 90,
    describe: (hit) => [t('Docs'), ...lineOf(hit)],
  },
  { id: 'tags', title: () => t('Tags'), order: 100, describe: () => [t('Tags')] },
  { id: 'examples', title: () => t('Examples'), order: 110, describe: example },
];
