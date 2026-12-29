import type { FailureKind, SendReport, SendSettings } from '@/engine/api';
import { openProxy } from '@/features/parts/openProxy';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { writeNow } from '@/state/later';
import { showSection } from '@/state/sections';
import { changeSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { send } from '../request/UrlBar';
import type { Step } from './advice';

/** What can be fixed at once for each error kind. The most common first. */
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
  const certificates = page(t('Open Certificates'), 'certificates');
  const proxy: Step = { label: t('Open proxy settings'), run: () => void openProxy(id) };
  const settings = show(t('Open request settings'), 'settings');

  const fixes: Partial<Record<FailureKind, Step[]>> = {
    certificate: [
      set(t('Turn off certificate checks for this request and send again'), { verifyTls: false }),
      certificates,
    ],
    notTls: plainHttp(id),
    tls: [settings],
    clientCertificate: [certificates],
    certificateFile: [certificates],
    proxy: [proxy],
    connect: error.code === 'ECONNREFUSED' ? [] : [proxy],
    timeout: [set(t('Wait as long as it takes and send again'), { timeoutMs: 0 }), settings],
    redirects: [
      set(t('Stop following redirects and send again'), { followRedirects: false }),
      settings,
    ],
    protocol: [set(t('Accept a malformed response and send again'), { lenientParsing: true })],
    bodyTooLarge: [page(t('Open Sending settings'), 'send')],
    header: [show(t('Open Headers'), 'headers')],
    outsideFile: [allowOutside(id)],
    file: [show(t('Open Body'), 'body')],
    loginNeeded: [show(t('Open Authorization'), 'auth')],
    token: [show(t('Open Authorization'), 'auth')],
  };
  return fixes[error.kind] ?? [];
}

function plainHttp(id: string): Step[] {
  const doc = docOf(id)?.doc;
  const secure = /^\s*https:/i;
  // An address starting with a variable has to be fixed in the variable.
  if (doc?.kind !== 'request' || !secure.test(doc.url)) return [];
  const run = () => {
    editDoc<'request'>(id, ({ url }) => ({ url: url.replace(secure, 'http:') }));
    void send(id);
  };
  return [{ label: t('Change to http:// and send again'), run }];
}

function allowOutside(id: string): Step {
  const run = async () => {
    changeSettings({ files: { allowOutside: true } });
    // The engine reads settings from the file, so they must be written before sending.
    await writeNow();
    await send(id);
  };
  return { label: t('Allow files outside the workspace and send again'), run: () => void run() };
}
