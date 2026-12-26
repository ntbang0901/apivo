import { Info } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { recall } from '@/state/memory';
import { activeItem } from '@/state/tabs';
import { english } from './english';
import { InfoPanel } from './InfoPanel';

export const info: Feature = {
  id: 'info',
  english,
  sidePanels: [
    {
      id: 'info',
      title: () => t('Thông tin'),
      icon: Info,
      order: 90,
      accepts: (tab) => tab?.type === 'item',
      component: InfoPanel,
    },
  ],
  commands: [
    {
      id: 'view.info',
      title: () => t('Xem thông tin của phần tử đang mở'),
      shortcut: 'Mod+I',
      icon: Info,
      enabled: () => activeItem() !== null,
      menu: ['view', 236],
      run: () => showArea('sidePanel', recall('sidePanel', null) === 'info' ? null : 'info'),
    },
  ],
};
