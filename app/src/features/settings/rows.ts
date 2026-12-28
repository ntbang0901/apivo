import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { SETTING_GROUPS } from '../parts/sendSettings';
import { type SettingPath, titleOf } from './catalog';

const named = (...paths: SettingPath[]): string[] => paths.map(titleOf);

/**
 * Các dòng của từng trang mà bảng lệnh mở thẳng tới được. Dòng chỉ hiện ra khi bật một dòng khác
 * thì không kể, vì lúc mở trang có thể chưa thấy nó.
 */
export const ROWS = {
  general: () => [
    ...named('language', 'zoom', 'requestLayout'),
    t('Reset layout'),
    ...named('variableColumns', 'previewTabs', 'tabIcons', 'wrapTabs', 'confirmClose', 'autoSave'),
  ],
  // Kiểu dùng quyết định trang đang có lưới nào, mà bảng lệnh chỉ kể những dòng mở ra là thấy.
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
  data: () => [
    t('Back up the whole workspace'),
    t('Data dump for Postman'),
    t('Move to another machine'),
    t('Reset every setting to its default'),
    titleOf('trashDays'),
    titleOf('datasets.cacheGb'),
  ],
};
