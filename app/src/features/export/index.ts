import { Archive, Download, PackageOpen } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { openExport, openExportHere } from './open';
import { vietnamese } from './vietnamese';

function exportMenu(nodes: TreeNode[]): MenuEntry[] {
  if (!nodes.length) return [];
  const items = nodes.map(({ id }) => id);
  return [{ label: t('Export…'), icon: Download, onSelect: () => openExport({ items }) }];
}

export const exporting: Feature = {
  id: 'export',
  vietnamese,
  commands: [
    {
      id: 'export.open',
      title: () => t('Export…'),
      icon: Download,
      menu: ['file', 137],
      run: openExportHere,
    },
    {
      id: 'export.backup',
      title: () => t('Back up the whole workspace…'),
      icon: Archive,
      run: () => openExport({ format: 's1post' }),
    },
    {
      id: 'export.dump',
      title: () => t('Export a data dump for Postman…'),
      icon: PackageOpen,
      run: () => openExport({ format: 'postman-dump' }),
    },
  ],
  itemMenus: [{ id: 'export', order: 85, entries: exportMenu }],
};
