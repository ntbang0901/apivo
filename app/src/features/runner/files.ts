import type { RunEntry, RunFormat } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import type { MenuEntry } from '@/ui/Menu';
import { toast } from '@/ui/toast';
import { openResult } from './tab';

const ENDINGS: Record<RunFormat, string> = {
  json: 'json',
  junit: 'xml',
  html: 'html',
  csv: 'csv',
  har: 'har',
};

/** Bỏ những ký tự mà hệ điều hành không cho đặt trong tên file. */
const fileName = (name: string) => name.replace(/[\\/:*?"<>|\s]+/g, '-').slice(0, 80) || 'run';

async function exportRun({ id, name }: RunEntry, format: RunFormat): Promise<void> {
  await attempt(t("Couldn't export the results"), async () => {
    const path = await platform.pickSavePath({
      title: t('Export run results'),
      name: `${fileName(name)}.${ENDINGS[format]}`,
    });
    if (!path) return;
    await call('run.export', { run: id, format, path });
    toast(t('Results exported'), {
      kind: 'ok',
      description: t('{path}. Secret values are hidden.', { path }),
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  });
}

export const exportMenu = (entry: RunEntry): MenuEntry[] => {
  const one = (label: string, format: RunFormat) => ({
    label,
    onSelect: () => void exportRun(entry, format),
  });
  return [
    one(t('JSON, can be opened here again…'), 'json'),
    one(t('HTML, to share with others…'), 'html'),
    one(t('JUnit, for CI systems…'), 'junit'),
    one(t('CSV, for spreadsheets…'), 'csv'),
    one(t('HAR, all network traffic…'), 'har'),
  ];
};

/** Mở lại kết quả đã xuất từ app này, hoặc file kết quả của Newman và Postman. */
export async function importRun(): Promise<void> {
  await attempt(t("Couldn't open the results file"), async () => {
    const [path] = await platform.pickFiles({
      title: t('Choose a run results file'),
      types: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!path) return;
    const entry = await call('run.import', { path });
    openResult(entry.id);
  });
}
