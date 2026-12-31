import type { AppSettings, ClientCertificate } from '@/engine/api';
import { fieldOf } from '@/features/parts/SettingsEditor';
import { SETTING_GROUPS, URL_RULES } from '@/features/parts/sendSettings';
import { formatNumber, t } from '@/i18n';
import { equal } from '@/state/equal';
import { themeById, themeName } from '@/styles/themes';

/** The name of each setting. A dot means an entry inside a group of `AppSettings`. */
const TITLES = {
  theme: () => t('Theme mode'),
  fixedTheme: () => t('Theme'),
  dayTheme: () => t('Daytime theme'),
  nightTheme: () => t('Nighttime theme'),
  language: () => t('Language'),
  zoom: () => t('Interface size'),
  requestLayout: () => t('Response position'),
  variableColumns: () => t('Variable table'),
  tabIcons: () => t('Show the method or an icon next to the tab name'),
  wrapTabs: () => t('Wrap tabs onto more rows when they run out of room'),
  previewTabs: () => t('Single click opens a preview tab'),
  confirmClose: () => t('Ask before closing a tab with unsaved changes'),
  autoSave: () => t('Save automatically'),
  'editor.fontFamily': () => t('Font'),
  'editor.fontSize': () => t('Font size'),
  'editor.indent': () => t('Indent size'),
  'editor.useTabs': () => t('Indent with tabs'),
  'editor.wordWrap': () => t('Wrap long lines'),
  'editor.lineNumbers': () => t('Show line numbers'),
  'editor.closeBrackets': () => t('Close brackets automatically'),
  'editor.closeQuotes': () => t('Close quotes automatically'),
  'editor.variableSuggestions': () => t('Suggest variables while typing'),
  'editor.vim': () => t('Use Vim keys'),
  sendNoCache: () => 'Cache-Control: no-cache',
  requestIdHeader: () => t('A unique ID for every send'),
  maxResponseMb: () => t('Largest response'),
  scriptTimeoutMs: () => t('Longest script run'),
  'files.allowOutside': () => t('Let requests send files outside the workspace folder'),
  grpcReflection: () => t('Ask servers for their method list'),
  'response.jsonFirst': () => t('Response format detection'),
  'response.keepLinkHeaders': () => t('Keep headers when opening links from a response'),
  'proxy.mode': () => t('Use a proxy'),
  'proxy.kind': () => t('Proxy type'),
  'proxy.host': () => t('Proxy host'),
  'proxy.port': () => t('Proxy port'),
  'proxy.username': () => t('Proxy username'),
  'proxy.bypass': () => t('Addresses that skip the proxy'),
  'proxy.tunnel': () => t('Tunnel http:// as well'),
  certificates: () => t('Your certificates'),
  caFiles: () => t('Extra trusted CAs'),
  tlsKeyLog: () => t('Write TLS session keys to a file'),
  'history.enabled': () => t('Record every send'),
  'history.saveResponses': () => t('Keep response bodies too'),
  'history.maxResponseMb': () => t('Largest body to keep'),
  'history.keep': () => t('Number of sends to keep'),
  'runs.keep': () => t('Number of collection runs to keep'),
  'monitors.keepRuns': () => t('Recent runs of each monitor kept in detail'),
  'monitors.keepBad': () => t('Failed runs of each monitor kept in detail'),
  'monitors.keepDays': () => t('Days to keep monitor results'),
  'datasets.cacheGb': () => t('Largest size of the dataset cache'),
  'changes.keep': () => t('Old versions kept per item'),
  'changes.days': () => t('Keep old versions for'),
  'mocks.keep': () => t('Mock runs kept'),
  'vault.lockAfterMin': () => t('Lock the vault when idle'),
  'vault.lockOnSleep': () => t('Lock the vault when the computer sleeps'),
  'vault.scripts': () => t('When a script uses the vault'),
  'vault.storeCacheMin': () => t('Keep values from external stores'),
  trashDays: () => t('Keep deleted items in the trash'),
  shortcuts: () => t('Keyboard layout'),
  shortcutsOn: () => t('Use keyboard shortcuts'),
  syncListen: () => t('Connection mode'),
  checkUpdates: () => t('Check for updates automatically'),
  'agents.quickActions': () => t('Show AI actions'),
  'agents.enabled': () => t('Let AI agents use the app'),
  'agents.keepDays': () => t('Keep AI chats'),
};

export type SettingPath = keyof typeof TITLES;

export const titleOf = (path: SettingPath): string => TITLES[path]();

type Group = Record<string, unknown>;

export function valueAt(settings: AppSettings, path: string): unknown {
  const [group = '', key] = path.split('.');
  const value = settings[group as keyof AppSettings];
  return key ? (value as Group | undefined)?.[key] : value;
}

/** The part of `AppSettings` to change to give this entry a new value. */
export function withValue(
  settings: AppSettings,
  path: string,
  value: unknown,
): Partial<AppSettings> {
  const [group = '', key] = path.split('.');
  if (!key) return { [group]: value };
  return { [group]: { ...(settings[group as keyof AppSettings] as Group), [key]: value } };
}

export interface Difference {
  path: string;
  title: string;
  /** Both are empty when the value says nothing by itself, such as a keymap. */
  before: string;
  after: string;
}

/** Which entries two sets of settings differ in, in settings page order. */
export function differences(before: AppSettings, after: AppSettings): Difference[] {
  const send = SETTING_GROUPS.flatMap(({ rows }) => rows).map((row): [string, string] => [
    `send.${fieldOf(row)}`,
    row.title(),
  ]);
  const own = Object.entries(TITLES).map(([path, title]): [string, string] => [path, title()]);
  return [...own, ...send].flatMap(([path, title]) => {
    const [old, next] = [valueAt(before, path), valueAt(after, path)];
    if (equal(old, next)) return [];
    return { path, title, before: describe(path, old), after: describe(path, next) };
  });
}

/** A theme name is free text in the settings file and may come from a newer app version. */
function nameOfTheme(id: string): string {
  if (!id) return t('Default');
  const theme = themeById(id);
  return theme ? themeName(theme) : t('{name} (not in this version)', { name: id });
}

/** Names shown in settings for values the app calls by short codes. */
const NAMES: Partial<Record<string, Record<string, () => string>>> = {
  theme: {
    system: () => t('Match system'),
    light: () => t('Single light theme'),
    dark: () => t('Single dark theme'),
  },
  language: { system: () => t('System'), vi: () => 'Tiếng Việt', en: () => 'English' },
  requestLayout: {
    rows: () => t('Below'),
    columns: () => t('Right'),
    auto: () => t('Automatic§width'),
  },
  'send.urlRules': Object.fromEntries(URL_RULES.map(({ value, label }) => [value, label])),
  variableColumns: { one: () => t('One value column'), two: () => t('Initial and Current') },
  'vault.scripts': { ask: () => t('Ask first'), never: () => t('Always deny') },
  'proxy.mode': {
    system: () => t('System'),
    custom: () => t('Custom'),
    off: () => t('Off§proxy'),
  },
};

/** What the settings page calls an entry. `null` for one it does not show. */
export function nameOfSetting(path: string): string | null {
  if (path in TITLES) return titleOf(path as SettingPath);
  const rows = SETTING_GROUPS.flatMap(({ rows }) => rows);
  return rows.find((row) => `send.${fieldOf(row)}` === path)?.title() ?? null;
}

export function describe(path: string, value: unknown): string {
  if (typeof value === 'boolean') return value ? t('On') : t('Off');
  if (typeof value === 'number') return formatNumber(value);
  if (path.endsWith('Theme')) return nameOfTheme(String(value));
  if (typeof value === 'string') return NAMES[path]?.[value]?.() ?? (value || t('Leave empty'));
  if (Array.isArray(value)) return value.map(nameOfEntry).join(', ') || t('Leave empty');
  return '';
}

/** A certificate says which file, for which address. */
function nameOfEntry(entry: string | ClientCertificate): string {
  if (typeof entry === 'string') return entry;
  return entry.host ? `${entry.cert} (${entry.host})` : entry.cert;
}
