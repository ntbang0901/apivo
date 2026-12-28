import { Database, FilePlus2, Sparkles, Wand2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { newFromFile, useSample } from './actions';
import { DatasetEditor } from './DatasetEditor';
import { DatasetRows } from './DatasetRows';
import { DatasetsView, useDatasetMatches } from './DatasetsView';
import { dataDrop } from './drop';
import { vietnamese } from './vietnamese';
import './follow';
import { openGenerate } from './GenerateDialog';
import { isInView, openInView } from './place';
import { leaveYaml, TEXT_TAB, YamlLabel, YamlTab } from './yaml';

export const datasets: Feature = {
  id: 'datasets',
  vietnamese,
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
      title: () => t('Data'),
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
      title: () => t('Dataset from a file…'),
      icon: FilePlus2,
      menu: ['file', 125],
      run: newFromFile,
    },
    {
      id: 'dataset.sample',
      title: () => t('Sample dataset of 100 customers'),
      icon: Sparkles,
      run: useSample,
    },
    {
      id: 'dataset.generate',
      title: () => t('Generate test data…'),
      icon: Wand2,
      run: () => openGenerate(null),
    },
    {
      id: 'view.datasets',
      title: () => t('Open Data'),
      icon: Database,
      menu: ['view', 322],
      run: () => showArea('sidebar', 'datasets'),
    },
  ],
};
