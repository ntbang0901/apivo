import { Cookie } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { openCookies } from '../parts/cookies';
import { listenForAsks } from './asks';
import { CookiesLabel, CookiesTab } from './CookiesTab';
import { importCookies } from './state';
import { vietnamese } from './vietnamese';

listenForAsks();

export const cookies: Feature = {
  id: 'cookies',
  vietnamese,
  tabs: [{ type: 'cookies', component: CookiesTab, label: CookiesLabel }],
  tools: [
    {
      id: 'cookies',
      order: 10,
      title: () => t('Cookie jar'),
      icon: Cookie,
      command: 'cookies.open',
      note: () => (useSettings.getState().send.useCookies === false ? t('off') : undefined),
      run: () => openCookies(),
    },
  ],
  commands: [
    {
      id: 'cookies.open',
      title: () => t('Open cookie jar'),
      icon: Cookie,
      menu: ['view', 320],
      run: () => openCookies(),
    },
    {
      id: 'cookies.import',
      title: () => t('Import cookies from cookies.txt'),
      icon: Cookie,
      run: async () => {
        openCookies();
        await importCookies();
      },
    },
  ],
};
