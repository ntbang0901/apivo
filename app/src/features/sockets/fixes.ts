import type { FailureKind, SendReport, SendSettings } from '@/engine/api';
import { openProxy } from '@/features/parts/openProxy';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { docOf, editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { openSettings } from '@/state/settingsPage';
import { connect } from './live';

export interface Fix {
  label: string;
  run: () => void;
}

/** Những cách sửa ngay được khi bắt tay hỏng. Cách hay dùng nhất đứng đầu. */
export function fixesFor(id: string, report: SendReport): Fix[] {
  const { error, response } = report;
  if (!error) return [];
  if (error.keystore) return contributions('sendFixes').flatMap(({ steps }) => steps(id, report));
  const set = (label: string, change: Partial<SendSettings>): Fix => ({
    label,
    run: () => {
      editDoc<'websocket'>(id, ({ settings }) => ({ settings: { ...settings, ...change } }));
      void connect(id);
    },
  });
  const show = (label: string, section: string): Fix => ({
    label,
    run: () => showSection('websocket', id, section),
  });
  const page = (label: string, name: string): Fix => ({ label, run: () => openSettings(name) });
  const certificates = page(t('Mở trang Chứng chỉ'), 'certificates');
  const proxy: Fix = { label: t('Mở cài đặt proxy'), run: () => void openProxy(id) };
  const settings = show(t('Mở Cài đặt'), 'settings');
  const auth = show(t('Mở Xác thực'), 'auth');

  if (response) {
    const status = response.status;
    if (status === 401 || status === 403) return [auth, show(t('Mở Headers'), 'headers')];
    if (status >= 300 && status < 400) return [settings];
    return [show(t('Mở Params'), 'params')];
  }
  const fixes: Partial<Record<FailureKind, Fix[]>> = {
    certificate: [
      set(t('Bỏ kiểm tra chứng chỉ cho kết nối này rồi nối lại'), { verifyTls: false }),
      certificates,
    ],
    notTls: plainSocket(id),
    tls: [settings],
    clientCertificate: [certificates],
    certificateFile: [certificates],
    proxy: [proxy],
    connect: error.code === 'ECONNREFUSED' ? [] : [proxy],
    timeout: [set(t('Bỏ giới hạn chờ rồi nối lại'), { timeoutMs: 0 }), settings],
    redirects: [set(t('Tắt tự chuyển hướng rồi nối lại'), { followRedirects: false }), settings],
    header: [show(t('Mở Headers'), 'headers')],
    loginNeeded: [auth],
    token: [auth],
  };
  return fixes[error.kind] ?? [];
}

function plainSocket(id: string): Fix[] {
  const doc = docOf(id)?.doc;
  const secure = /^\s*wss:/i;
  // Địa chỉ mở đầu bằng biến thì phải sửa ở biến.
  if (doc?.kind !== 'websocket' || !secure.test(doc.url)) return [];
  const run = () => {
    editDoc<'websocket'>(id, ({ url }) => ({ url: url.replace(secure, 'ws:') }));
    void connect(id);
  };
  return [{ label: t('Đổi sang ws:// rồi nối lại'), run }];
}
