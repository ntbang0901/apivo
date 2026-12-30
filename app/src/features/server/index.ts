import { ServerCog } from 'lucide-react';
import { call } from '@/engine/client';
import { openServer } from '@/features/parts/openServer';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openSettings } from '@/state/settingsPage';
import { ServerLabel, ServerTab } from './ServerTab';
import { vietnamese as upkeep } from './upkeep/vietnamese';
import { vietnamese } from './vietnamese';

/** Opens the server one is signed in to; with none, the page where one is added. */
async function manage(): Promise<void> {
  const signed = (await call('remote.list')).find((one) => one.account);
  if (signed) openServer(signed.id);
  else openSettings('server');
}

export const server: Feature = {
  id: 'server',
  vietnamese: { ...upkeep, ...vietnamese },
  tabs: [{ type: 'server', component: ServerTab, label: ServerLabel }],
  commands: [
    {
      id: 'server.manage',
      title: () => t('Manage server'),
      icon: ServerCog,
      menu: ['view', 308],
      run: manage,
    },
  ],
};
