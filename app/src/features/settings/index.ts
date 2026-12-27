import {
  BadgeCheck,
  Braces,
  Database,
  History,
  Info,
  Keyboard,
  Monitor,
  Moon,
  Palette,
  Send,
  SlidersHorizontal,
  SquareCode,
  SquareTerminal,
  Sun,
  Vault,
  Waypoints,
} from 'lucide-react';
import { followSystem } from '@/features/parts/themes';
import { t } from '@/i18n';
import type { Command, Feature } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { previewTheme } from '@/state/theme';
import { THEMES, themeName } from '@/styles/themes';
import { english } from './english';
import { AboutPage } from './pages/AboutPage';
import { CertificatesPage } from './pages/CertificatesPage';
import { CommandLinePage } from './pages/CommandLinePage';
import { DataPage } from './pages/DataPage';
import { EditorPage } from './pages/EditorPage';
import { GeneralPage } from './pages/GeneralPage';
import { HistoryPage } from './pages/HistoryPage';
import { ProxyPage } from './pages/ProxyPage';
import { ResponsePage } from './pages/ResponsePage';
import { SendPage } from './pages/SendPage';
import { ShortcutsPage } from './pages/ShortcutsPage';
import { ThemePage } from './pages/ThemePage';
import { VaultPage } from './pages/VaultPage';
import { ROWS } from './rows';
import { SettingsLabel, SettingsTab } from './SettingsTab';
import { chooseNow } from './themes/actions';

const themeCommands: Command[] = [
  {
    id: 'theme.choose',
    title: () => t('Chọn theme…'),
    icon: Palette,
    menu: ['view', 440],
    run: () => openSettings('theme'),
  },
  {
    id: 'theme.follow',
    title: () => t('Theme: theo máy sáng tối'),
    icon: Monitor,
    enabled: () => useSettings.getState().theme !== 'system',
    run: followSystem,
  },
  ...THEMES.map(
    (theme): Command => ({
      id: `theme.use.${theme.id}`,
      title: () => t('Theme: {name}', { name: themeName(theme) }),
      icon: theme.kind === 'light' ? Sun : Moon,
      preview: () => {
        previewTheme(theme.id);
        return () => previewTheme(null);
      },
      run: () => chooseNow(theme),
    }),
  ),
];

export const settings: Feature = {
  id: 'settings',
  english,
  tabs: [
    { type: 'settings', component: SettingsTab, label: SettingsLabel, name: () => t('Cài đặt') },
  ],
  commands: [
    {
      id: 'app.shortcuts',
      title: () => t('Xem các phím tắt'),
      shortcut: 'Mod+/',
      icon: Keyboard,
      menu: ['help', 100],
      run: () => openSettings('shortcuts'),
    },
    {
      id: 'app.commandLine',
      title: () => t('Dùng lệnh {cli} trong terminal'),
      icon: SquareTerminal,
      menu: ['help', 110],
      run: () => openSettings('commandLine'),
    },
    ...themeCommands,
  ],
  tools: [
    {
      id: 'proxy',
      order: 40,
      title: () => 'Proxy',
      icon: Waypoints,
      run: () => openSettings('proxy'),
    },
  ],
  settings: [
    {
      id: 'general',
      title: () => t('Chung'),
      icon: SlidersHorizontal,
      order: 10,
      component: GeneralPage,
      rows: ROWS.general,
    },
    {
      id: 'theme',
      title: () => 'Theme',
      icon: Palette,
      order: 15,
      component: ThemePage,
      rows: ROWS.theme,
    },
    {
      id: 'editor',
      title: () => t('Soạn thảo'),
      icon: SquareCode,
      order: 20,
      component: EditorPage,
      rows: ROWS.editor,
    },
    {
      id: 'send',
      title: () => t('Cách gửi'),
      icon: Send,
      order: 30,
      component: SendPage,
      rows: ROWS.send,
    },
    {
      id: 'response',
      title: () => 'Response',
      icon: Braces,
      order: 35,
      component: ResponsePage,
      rows: ROWS.response,
    },
    {
      id: 'proxy',
      title: () => 'Proxy',
      icon: Waypoints,
      order: 40,
      component: ProxyPage,
      rows: ROWS.proxy,
    },
    {
      id: 'certificates',
      title: () => t('Chứng chỉ'),
      icon: BadgeCheck,
      order: 50,
      component: CertificatesPage,
      rows: ROWS.certificates,
    },
    {
      id: 'shortcuts',
      title: () => t('Phím tắt'),
      icon: Keyboard,
      order: 60,
      component: ShortcutsPage,
      rows: ROWS.shortcuts,
    },
    {
      id: 'history',
      title: () => t('Lịch sử'),
      icon: History,
      order: 65,
      component: HistoryPage,
      rows: ROWS.history,
    },
    {
      id: 'vault',
      title: () => t('Két bí mật'),
      icon: Vault,
      order: 67,
      component: VaultPage,
      rows: ROWS.vault,
    },
    {
      id: 'data',
      title: () => t('Dữ liệu'),
      icon: Database,
      order: 70,
      component: DataPage,
      rows: ROWS.data,
    },
    {
      id: 'commandLine',
      title: () => t('Dòng lệnh'),
      icon: SquareTerminal,
      order: 75,
      component: CommandLinePage,
    },
    { id: 'about', title: () => t('Giới thiệu'), icon: Info, order: 90, component: AboutPage },
  ],
};
