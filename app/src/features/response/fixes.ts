import type { FailureKind, SendReport, SendSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { docOf, editDoc } from '@/state/docs';
import { writeNow } from '@/state/later';
import { showSection } from '@/state/sections';
import { changeSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { nodeOf } from '@/state/tree';
import { send } from '../request/UrlBar';
import type { Step } from './advice';

/** Những cách sửa ngay được với từng loại lỗi. Cách hay dùng nhất đứng đầu. */
export function fixesFor(id: string, { error }: SendReport): Step[] {
  if (!error) return [];
  const set = (label: string, change: Partial<SendSettings>): Step => ({
    label,
    run: () => {
      editDoc<'request'>(id, ({ settings }) => ({ settings: { ...settings, ...change } }));
      void send(id);
    },
  });
  const show = (label: string, section: string): Step => ({
    label,
    run: () => showSection('request', id, section),
  });
  const page = (label: string, name: string): Step => ({ label, run: () => openSettings(name) });
  const certificates = page(t('Mở trang Chứng chỉ'), 'certificates');
  const proxy: Step = { label: t('Mở cài đặt proxy'), run: () => void openProxy(id) };
  const settings = show(t('Mở cài đặt của request'), 'settings');

  const fixes: Partial<Record<FailureKind, Step[]>> = {
    certificate: [
      set(t('Bỏ kiểm tra chứng chỉ cho request này rồi gửi lại'), { verifyTls: false }),
      certificates,
    ],
    notTls: plainHttp(id),
    tls: [settings],
    clientCertificate: [certificates],
    certificateFile: [certificates],
    proxy: [proxy],
    connect: error.code === 'ECONNREFUSED' ? [] : [proxy],
    timeout: [set(t('Chờ tới khi nào xong rồi gửi lại'), { timeoutMs: 0 }), settings],
    redirects: [set(t('Tắt tự chuyển hướng rồi gửi lại'), { followRedirects: false }), settings],
    protocol: [set(t('Chấp nhận response sai chuẩn rồi gửi lại'), { lenientParsing: true })],
    bodyTooLarge: [page(t('Mở cài đặt cách gửi'), 'send')],
    header: [show(t('Mở Headers'), 'headers')],
    outsideFile: [allowOutside(id)],
    file: [show(t('Mở Body'), 'body')],
    loginNeeded: [show(t('Mở Xác thực'), 'auth')],
    token: [show(t('Mở Xác thực'), 'auth')],
  };
  return fixes[error.kind] ?? [];
}

/** Collection hay folder có proxy riêng thì cài đặt của app không dính tới request này. */
async function openProxy(id: string): Promise<void> {
  const parent = nodeOf(id)?.parent ?? docOf(id)?.parent;
  const levels = parent ? await call('item.lineage', { id: parent }) : [];
  const own = levels.find((level) => level.settings.proxy);
  if (own?.settings.proxy?.mode !== 'custom') return openSettings('proxy');
  await openPlace(own.id, { pointer: '/settings/proxy/url', from: 0, to: 0 });
}

function plainHttp(id: string): Step[] {
  const doc = docOf(id)?.doc;
  const secure = /^\s*https:/i;
  // Địa chỉ mở đầu bằng biến thì phải sửa ở biến.
  if (doc?.kind !== 'request' || !secure.test(doc.url)) return [];
  const run = () => {
    editDoc<'request'>(id, ({ url }) => ({ url: url.replace(secure, 'http:') }));
    void send(id);
  };
  return [{ label: t('Đổi sang http:// rồi gửi lại'), run }];
}

function allowOutside(id: string): Step {
  const run = async () => {
    changeSettings({ files: { allowOutside: true } });
    // Phần ruột đọc cài đặt từ file, nên phải ghi xong rồi mới gửi.
    await writeNow();
    await send(id);
  };
  return { label: t('Cho phép gửi file nằm ngoài workspace rồi gửi lại'), run: () => void run() };
}
