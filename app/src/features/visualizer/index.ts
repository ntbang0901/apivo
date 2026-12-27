import { ChartColumn } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { requestOf } from '@/state/send';
import { english } from './english';
import { TAB } from './Page';
import { useHasPage, VisualizeSection } from './Section';
import { addSampleTable } from './sample';
import { tabName, VisualizerLabel, VisualizerTab } from './Tab';

export const visualizer: Feature = {
  id: 'visualizer',
  english,
  responseSections: [
    {
      id: 'visualize',
      title: () => t('Hiển thị'),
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
                label: t('Vẽ response thành bảng'),
                icon: ChartColumn,
                onSelect: () => void addSampleTable(id, report.id),
              },
            ]
          : [],
    },
  ],
  tabs: [{ type: TAB, component: VisualizerTab, label: VisualizerLabel, name: tabName }],
};
