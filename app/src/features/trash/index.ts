import { Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { type Feature, runCommand } from '@/shell/registry';
import { openTab } from '@/state/tabs';
import { TrashLabel, TrashView } from './TrashView';
import { vietnamese } from './vietnamese';

export const trash: Feature = {
  id: 'trash',
  vietnamese,
  tabs: [{ type: 'trash', component: TrashView, label: TrashLabel }],
  sidebar: [
    {
      id: 'trash',
      title: () => t('Trash'),
      icon: Trash2,
      order: 60,
      place: 'section',
      run: () => runCommand('trash.open'),
    },
  ],
  tools: [
    {
      id: 'trash',
      order: 50,
      title: () => t('Trash'),
      icon: Trash2,
      command: 'trash.open',
      run: () => openTab({ type: 'trash', id: 'trash' }),
    },
  ],
  commands: [
    {
      id: 'trash.open',
      title: () => t('Open the trash'),
      icon: Trash2,
      menu: ['file', 350],
      run: () => openTab({ type: 'trash', id: 'trash' }),
    },
  ],
};
