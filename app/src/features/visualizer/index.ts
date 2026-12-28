import { ChartColumn } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { requestOf } from '@/state/send';
import { TAB } from './Page';
import { useHasPage, VisualizeSection } from './Section';
import { addSampleTable } from './sample';
import { tabName, VisualizerLabel, VisualizerTab } from './Tab';
import { vietnamese } from './vietnamese';

export const visualizer: Feature = {
  id: 'visualizer',
  vietnamese,
  responseSections: [
    {
      id: 'visualize',
      title: () => t('Visualize'),
      order: 15,
      under: 'body',
      component: VisualizeSection,
      useShown: useHasPage,
    },
  ],
  responseMenus: [
    {
      id: 'visualizer',
      order: 40,
      entries: (id, report) =>
        !report.visualizer && report.response?.language === 'json' && requestOf(id) === id
          ? [
              {
                label: t('Render the response as a table'),
                icon: ChartColumn,
                onSelect: () => void addSampleTable(id, report.id),
              },
            ]
          : [],
    },
  ],
  tabs: [{ type: TAB, component: VisualizerTab, label: VisualizerLabel, name: tabName }],
};
