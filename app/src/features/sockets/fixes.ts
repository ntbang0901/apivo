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

/** What can be fixed at once when the handshake fails. The most common first. */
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
  const certificates = page(t('Open Certificates'), 'certificates');
  const proxy: Fix = { label: t('Open proxy settings'), run: () => void openProxy(id) };
  const settings = show(t('Open Settings'), 'settings');
  const auth = show(t('Open Authorization'), 'auth');

  if (response) {
    const status = response.status;
    if (status === 401 || status === 403) return [auth, show(t('Open Headers'), 'headers')];
    if (status >= 300 && status < 400) return [settings];
    return [show(t('Open Params'), 'params')];
  }
  const fixes: Partial<Record<FailureKind, Fix[]>> = {
    certificate: [
      set(t('Skip certificate verification for this connection and reconnect'), {
        verifyTls: false,
      }),
      certificates,
    ],
    notTls: plainSocket(id),
    tls: [settings],
    clientCertificate: [certificates],
    certificateFile: [certificates],
    proxy: [proxy],
    connect: error.code === 'ECONNREFUSED' ? [] : [proxy],
    timeout: [set(t('Remove the time limit and reconnect'), { timeoutMs: 0 }), settings],
    redirects: [
      set(t('Turn off automatic redirects and reconnect'), { followRedirects: false }),
      settings,
    ],
    header: [show(t('Open Headers'), 'headers')],
    loginNeeded: [auth],
    token: [auth],
  };
  return fixes[error.kind] ?? [];
}

function plainSocket(id: string): Fix[] {
  const doc = docOf(id)?.doc;
  const secure = /^\s*wss:/i;
  // An address starting with a variable has to be fixed in the variable.
  if (doc?.kind !== 'websocket' || !secure.test(doc.url)) return [];
  const run = () => {
    editDoc<'websocket'>(id, ({ url }) => ({ url: url.replace(secure, 'ws:') }));
    void connect(id);
  };
  return [{ label: t('Switch to ws:// and reconnect'), run }];
}
