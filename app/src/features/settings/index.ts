import {
  BadgeCheck,
  Database,
  Info,
  Keyboard,
  Send,
  SlidersHorizontal,
  SquareCode,
  Waypoints,
} from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openSettings } from '@/state/settingsPage';
import { english } from './english';
import { AboutPage } from './pages/AboutPage';
import { CertificatesPage } from './pages/CertificatesPage';
import { DataPage } from './pages/DataPage';
import { EditorPage } from './pages/EditorPage';
import { GeneralPage } from './pages/GeneralPage';
import { ProxyPage } from './pages/ProxyPage';
import { SendPage } from './pages/SendPage';
import { ShortcutsPage } from './pages/ShortcutsPage';
import { ROWS } from './rows';
import { SettingsLabel, SettingsTab } from './SettingsTab';

export const settings: Feature = {
  id: 'settings',
  english,
  tabs: [{ type: 'settings', component: SettingsTab, label: SettingsLabel }],
  commands: [
    {
      id: 'app.shortcuts',
      title: () => t('Xem các phím tắt'),
      icon: Keyboard,
      menu: ['help', 100],
      run: () => openSettings('shortcuts'),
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
    },
    {
      id: 'data',
      title: () => t('Dữ liệu'),
      icon: Database,
      order: 70,
      component: DataPage,
      rows: ROWS.data,
    },
    { id: 'about', title: () => t('Giới thiệu'), icon: Info, order: 90, component: AboutPage },
  ],
};
