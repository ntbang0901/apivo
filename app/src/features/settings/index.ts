import {
  BadgeCheck,
  Braces,
  Database,
  History,
  Info,
  Keyboard,
  Send,
  SlidersHorizontal,
  SquareCode,
  SquareTerminal,
  Vault,
  Waypoints,
} from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openSettings } from '@/state/settingsPage';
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
import { VaultPage } from './pages/VaultPage';
import { ROWS } from './rows';
import { SettingsLabel, SettingsTab } from './SettingsTab';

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
