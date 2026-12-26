import type { Feature } from '@/shell/registry';
import { english } from './english';
import { ScanNotices } from './Notices';
import { startScanWatch } from './watch';

startScanWatch();

export const scan: Feature = {
  id: 'scan',
  english,
  editorNotices: [{ id: 'scan', order: 10, component: ScanNotices }],
};
