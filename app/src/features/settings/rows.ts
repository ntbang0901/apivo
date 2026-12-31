import { saidIn, t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { SETTING_GROUPS } from '../parts/sendSettings';
import { type SettingPath, titleOf } from './catalog';

/** Someone who cannot read the language on screen still finds where to change it. */
export function wordsOfRow(row: string): string {
  const title = () => titleOf('language');
  if (row !== title()) return '';
  return [saidIn('en', title), saidIn('vi', title), 'English', 'Vietnamese', 'Tiếng Việt'].join(
    ' ',
  );
}

const named = (...paths: SettingPath[]): string[] => paths.map(titleOf);

/**
 * Each page's rows the command palette can open directly. Rows that only appear when another is on are left
 * out, since they may not show when the page opens.
 */
export const ROWS = {
  general: () => [
    ...named('language', 'zoom', 'requestLayout'),
    t('Reset layout'),
    ...named('variableColumns', 'previewTabs', 'tabIcons', 'wrapTabs', 'confirmClose', 'autoSave'),
  ],
  // The mode decides which grids the page has, and the palette only lists rows visible on opening.
  theme: () => [
    ...(useSettings.getState().theme === 'system'
      ? named('theme', 'dayTheme', 'nightTheme')
      : named('theme', 'fixedTheme')),
    t('Color sources and licenses'),
  ],
  editor: () =>
    named(
      'editor.fontFamily',
      'editor.fontSize',
      'editor.indent',
      'editor.useTabs',
      'editor.wordWrap',
      'editor.lineNumbers',
      'editor.closeBrackets',
      'editor.closeQuotes',
      'editor.variableSuggestions',
      'editor.vim',
    ),
  send: () => [
    ...SETTING_GROUPS.flatMap(({ rows }) => rows.map(({ title }) => title())),
    ...named(
      'sendNoCache',
      'requestIdHeader',
      'maxResponseMb',
      'scriptTimeoutMs',
      'files.allowOutside',
      'grpcReflection',
    ),
  ],
  response: () => named('response.jsonFirst', 'response.keepLinkHeaders'),
  proxy: () => named('proxy.mode'),
  certificates: () => named('certificates', 'caFiles', 'tlsKeyLog'),
  shortcuts: () => named('shortcutsOn', 'shortcuts'),
  history: () =>
    named(
      'history.enabled',
      'history.saveResponses',
      'history.maxResponseMb',
      'history.keep',
      'runs.keep',
      'changes.keep',
      'changes.days',
      'mocks.keep',
    ),
  vault: () =>
    named('vault.lockAfterMin', 'vault.lockOnSleep', 'vault.storeCacheMin', 'vault.scripts'),
  agents: () => named('agents.enabled', 'agents.quickActions', 'agents.keepDays'),
  data: () => [
    t('Back up the whole workspace'),
    t('Data dump for Postman'),
    t('Move to another machine'),
    t('Reset every setting to its default'),
    titleOf('trashDays'),
    titleOf('datasets.cacheGb'),
  ],
};
