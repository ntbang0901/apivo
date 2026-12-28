import { Info } from 'lucide-react';
import { t } from '@/i18n';
import { toggleView } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { activeItem } from '@/state/tabs';
import { InfoPanel } from './InfoPanel';
import { vietnamese } from './vietnamese';

export const info: Feature = {
  id: 'info',
  vietnamese,
  sidePanels: [
    {
      id: 'info',
      title: () => t('Info'),
      icon: Info,
      order: 90,
      accepts: (tab) => tab?.type === 'item',
      component: InfoPanel,
    },
  ],
  commands: [
    {
      id: 'view.info',
      title: () => t('Show details of the open item'),
      shortcut: 'Mod+I',
      icon: Info,
      enabled: () => activeItem() !== null,
      menu: ['view', 236],
      run: () => toggleView('sidePanel', 'info'),
    },
  ],
};
