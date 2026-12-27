import { Database, FilePlus2, Sparkles, Wand2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { newFromFile, useSample } from './actions';
import { DatasetEditor } from './DatasetEditor';
import { DatasetRows } from './DatasetRows';
import { DatasetsView, useDatasetMatches } from './DatasetsView';
import { dataDrop } from './drop';
import { english } from './english';
import './follow';
import { openGenerate } from './GenerateDialog';
import { isInView, openInView } from './place';
import { leaveYaml, TEXT_TAB, YamlLabel, YamlTab } from './yaml';

export const datasets: Feature = {
  id: 'datasets',
  english,
  editors: { dataset: DatasetEditor },
  runSources: [
    {
      id: 'dataset',
      title: () => 'Dataset',
      uses: (config) => Boolean(config.rows),
      component: DatasetRows,
    },
  ],
  sidebar: [
    {
      id: 'datasets',
      title: () => t('Dữ liệu'),
      icon: Database,
      order: 40,
      place: 'section',
      component: DatasetsView,
      useMatches: useDatasetMatches,
    },
  ],
  tabs: [{ type: TEXT_TAB, component: YamlTab, label: YamlLabel, leave: leaveYaml }],
  fileDrops: [dataDrop],
  partEditors: [{ id: 'view', holds: isInView, open: openInView }],
  creators: [
    {
      id: 'dataset',
      title: () => 'Dataset',
      icon: Database,
      order: 30,
      run: () => {
        showArea('sidebar', 'datasets');
        return newFromFile();
      },
    },
  ],
  commands: [
    {
      id: 'dataset.fromFile',
      title: () => t('Dataset từ file…'),
      icon: FilePlus2,
      menu: ['file', 125],
      run: newFromFile,
    },
    {
      id: 'dataset.sample',
      title: () => t('Dataset mẫu 100 khách'),
      icon: Sparkles,
      run: useSample,
    },
    {
      id: 'dataset.generate',
      title: () => t('Sinh dữ liệu thử…'),
      icon: Wand2,
      run: () => openGenerate(null),
    },
    {
      id: 'view.datasets',
      title: () => t('Mở Dữ liệu'),
      icon: Database,
      menu: ['view', 322],
      run: () => showArea('sidebar', 'datasets'),
    },
  ],
};
