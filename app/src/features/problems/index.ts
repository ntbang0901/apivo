import { TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { openProblems, ProblemsStatus } from './ProblemsStatus';
import { ProblemsLabel, ProblemsTab } from './ProblemsTab';
import { watchProblems } from './state';

watchProblems();

export const problems: Feature = {
  id: 'problems',
  english,
  tabs: [
    { type: 'problems', component: ProblemsTab, label: ProblemsLabel, name: () => t('Vấn đề') },
  ],
  status: [
    {
      id: 'problems',
      title: () => t('Vấn đề'),
      side: 'left',
      order: 45,
      component: ProblemsStatus,
    },
  ],
  commands: [
    {
      id: 'problems.open',
      title: () => t('Xem vấn đề của workspace'),
      icon: TriangleAlert,
      menu: ['view', 335],
      run: openProblems,
    },
  ],
};
