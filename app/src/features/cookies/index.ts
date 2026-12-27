import { Cookie } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { openCookies } from '../parts/cookies';
import { listenForAsks } from './asks';
import { CookiesLabel, CookiesTab } from './CookiesTab';
import { english } from './english';
import { importCookies } from './state';

listenForAsks();

export const cookies: Feature = {
  id: 'cookies',
  english,
  tabs: [{ type: 'cookies', component: CookiesTab, label: CookiesLabel }],
  tools: [
    {
      id: 'cookies',
      order: 10,
      title: () => t('Kho cookie'),
      icon: Cookie,
      command: 'cookies.open',
      note: () => (useSettings.getState().send.useCookies === false ? t('tắt') : undefined),
      run: () => openCookies(),
    },
  ],
  commands: [
    {
      id: 'cookies.open',
      title: () => t('Mở kho cookie'),
      icon: Cookie,
      menu: ['view', 320],
      run: () => openCookies(),
    },
    {
      id: 'cookies.import',
      title: () => t('Nhập cookie từ cookies.txt'),
      icon: Cookie,
      run: async () => {
        openCookies();
        await importCookies();
      },
    },
  ],
};
