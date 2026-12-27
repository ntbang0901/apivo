import { Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openTab } from '@/state/tabs';
import { english } from './english';
import { TrashLabel, TrashView } from './TrashView';

export const trash: Feature = {
  id: 'trash',
  english,
  tabs: [{ type: 'trash', component: TrashView, label: TrashLabel }],
  tools: [
    {
      id: 'trash',
      order: 50,
      title: () => t('Thùng rác'),
      icon: Trash2,
      command: 'trash.open',
      run: () => openTab({ type: 'trash', id: 'trash' }),
    },
  ],
  commands: [
    {
      id: 'trash.open',
      title: () => t('Mở thùng rác'),
      icon: Trash2,
      menu: ['file', 350],
      run: () => openTab({ type: 'trash', id: 'trash' }),
    },
  ],
};
