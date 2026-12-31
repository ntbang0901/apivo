import type { AppInfo, AppSettings, Doc, TreeNode } from '@/engine/api';
import { blankSettings } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { fillTree } from '@/state/tree';

export const appInfo: AppInfo = {
  version: '0.1.0',
  platform: 'macos',
  dataDir: '/may',
  workspacesDir: '/nha/apivo',
  logFile: '/may/logs/apivo.log',
};

/** Settings as just installed. */
export const appSettings = (change: Partial<AppSettings> = {}): AppSettings => ({
  theme: 'system',
  fixedTheme: '',
  dayTheme: 'ember-light',
  nightTheme: 'ember-dark',
  language: 'en',
  zoom: 100,
  requestLayout: 'rows',
  variableColumns: 'one',
  tabIcons: true,
  wrapTabs: false,
  previewTabs: true,
  confirmClose: true,
  autoSave: false,
  grpcReflection: true,
  editor: {
    fontFamily: '',
    fontSize: 12,
    indent: 4,
    useTabs: false,
    wordWrap: true,
    lineNumbers: true,
    closeBrackets: true,
    closeQuotes: true,
    variableSuggestions: true,
    vim: false,
  },
  send: {
    ...blankSettings(),
    httpVersion: '1.1',
    verifyTls: true,
    followRedirects: true,
    maxRedirects: 10,
    keepMethod: false,
    keepAuthorization: false,
    sendReferer: true,
    urlRules: 'new',
    encodeUrl: true,
    useCookies: true,
    alwaysSendBody: false,
    lenientParsing: false,
    serverCipherOrder: false,
    timeoutMs: 0,
  },
  scriptTimeoutMs: 0,
  maxResponseMb: 200,
  sendNoCache: true,
  requestIdHeader: '',
  files: { allowOutside: false },
  proxy: {
    mode: 'system',
    kind: 'http',
    host: '',
    port: 8080,
    username: '',
    bypass: [],
    tunnel: false,
  },
  certificates: [],
  caFiles: [],
  tlsKeyLog: '',
  response: { jsonFirst: false, keepLinkHeaders: false },
  history: { enabled: true, saveResponses: true, maxResponseMb: 5, keep: 1000 },
  runs: { keep: 50 },
  monitors: { keepRuns: 50, keepBad: 200, keepDays: 90 },
  datasets: { cacheGb: 10 },
  changes: { keep: 100, days: 90 },
  mocks: { keep: 20 },
  vault: { lockAfterMin: 15, lockOnSleep: true, scripts: 'ask', storeCacheMin: 60 },
  trashDays: 30,
  shortcuts: {},
  shortcutsOn: true,
  syncListen: 'auto',
  checkUpdates: true,
  agents: { enabled: true, keepDays: 90, quickActions: true },
  intro: { step: 0, done: true, tourDue: false },
  ...change,
});

export interface Item {
  id: string;
  doc: Doc;
  parent?: string;
  /** Open in a tab. */
  open?: boolean;
}

/** Presets tree, open item and settings, as when the app just started. Parents must come before children. */
export function fillWorld(items: Item[] = [], settings: Partial<AppSettings> = {}): void {
  const nodes = Object.fromEntries(items.map((item) => [item.id, nodeFor(item)]));
  for (const { id, parent } of items) {
    if (parent) nodes[parent]?.children.push(id);
  }
  const roots = (kind: Doc['kind']) =>
    items.filter(({ doc, parent }) => doc.kind === kind && !parent).map(({ id }) => id);
  fillTree({
    collections: roots('collection'),
    environments: roots('environment'),
    datasets: roots('dataset'),
    mocks: roots('mock'),
    nodes,
  });
  const open = items.filter((item) => item.open);
  useDocs.setState({
    docs: Object.fromEntries(
      open.map(({ id, doc }) => [
        id,
        { id, doc, saved: { doc, revision: '1' }, parent: null, dirty: false, outside: null },
      ]),
    ),
    problems: {},
  });
  useSettings.setState(appSettings(settings), true);
  useSession.setState({ phase: 'open' });
}

function nodeFor({ id, doc, parent }: Item): TreeNode {
  const request = doc.kind === 'request' ? doc : null;
  return {
    id,
    kind: doc.kind,
    name: doc.name,
    parent: parent ?? null,
    children: [],
    revision: '1',
    method: request?.method ?? null,
    url: request?.url ?? null,
    tags: 'tags' in doc ? doc.tags : [],
    status: doc.kind === 'collection' ? doc.status : null,
    color: doc.kind === 'environment' ? doc.color : null,
    examples: (request?.examples ?? []).map(({ id, name, response, baseline }) => ({
      id,
      name,
      status: response.status,
      baseline,
    })),
    problem: null,
    ...(doc.kind === 'mock'
      ? {
          mock: {
            collection: doc.collection,
            port: doc.port,
            answers: doc.answers ?? 'examples',
          },
        }
      : {}),
  };
}
