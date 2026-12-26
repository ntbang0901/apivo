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
  await attempt(t('Chưa xuất được kết quả'), async () => {
    const path = await platform.pickSavePath({
      title: t('Xuất kết quả chạy'),
      name: `${fileName(name)}.${ENDINGS[format]}`,
    });
    if (!path) return;
    await call('run.export', { run: id, format, path });
    toast(t('Đã xuất kết quả'), {
      kind: 'ok',
      description: t('{path}. Giá trị bí mật đã được che.', { path }),
      action: { label: t('Hiện file'), run: () => void platform.reveal(path) },
    });
  });
}

export const exportMenu = (entry: RunEntry): MenuEntry[] => {
  const one = (label: string, format: RunFormat) => ({
    label,
    onSelect: () => void exportRun(entry, format),
  });
  return [
    one(t('JSON, mở lại được trong app…'), 'json'),
    one(t('HTML, để gửi cho người khác xem…'), 'html'),
    one(t('JUnit, cho hệ thống CI…'), 'junit'),
    one(t('CSV, mở bằng bảng tính…'), 'csv'),
    one(t('HAR, mọi lượt gửi qua mạng…'), 'har'),
  ];
};

/** Mở lại kết quả đã xuất từ app này, hoặc file kết quả của Newman và Postman. */
export async function importRun(): Promise<void> {
  await attempt(t('Chưa mở được file kết quả'), async () => {
    const [path] = await platform.pickFiles({
      title: t('Chọn file kết quả chạy'),
      types: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!path) return;
    const entry = await call('run.import', { path });
    openResult(entry.id);
  });
}
