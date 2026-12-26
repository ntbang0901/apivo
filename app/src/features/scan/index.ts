import { ScanSearch, ShieldAlert } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openTab } from '@/state/tabs';
import { commitCheck, watchCommit } from './commit';
import { english } from './english';
import { ScanNotices } from './Notices';
import { ScanLabel, ScanTab } from './page/ScanTab';
import { runScan, useScanPage, watchScanPage } from './page/state';
import { startScanWatch } from './watch';

startScanWatch();
watchScanPage();
watchCommit();

const openScan = () => openTab({ type: 'scan', id: 'scan' });

export const scan: Feature = {
  id: 'scan',
  english,
  editorNotices: [{ id: 'scan', order: 10, component: ScanNotices }],
  tabs: [{ type: 'scan', component: ScanTab, label: ScanLabel, name: () => t('Bí mật bị lộ') }],
  commitChecks: [commitCheck],
  commands: [
    {
      id: 'scan.open',
      title: () => t('Mở trang bí mật bị lộ'),
      icon: ShieldAlert,
      menu: ['view', 337],
      run: openScan,
    },
    {
      id: 'scan.run',
      title: () => t('Quét bí mật trên mọi workspace'),
      icon: ScanSearch,
      enabled: () => !useScanPage.getState().job,
      run: () => {
        openScan();
        return runScan();
      },
    },
  ],
};
