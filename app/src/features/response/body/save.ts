import type { ResponseView, SendReport, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import type { MenuEntry } from '@/ui/Menu';
import { toast, toastError } from '@/ui/toast';
import { fileNameFor } from '../../request/save';
import { withoutIndent } from './preview/useTableCheck';
import type { Body } from './useBody';

interface Extra {
  view?: ViewOf;
  text?: string;
  head?: string;
}

async function save(
  report: SendReport,
  name: string,
  prepare: () => Extra | Promise<Extra>,
  note?: string,
): Promise<void> {
  try {
    const path = await platform.pickSavePath({ title: t('Save response'), name });
    if (!path) return;
    await call('response.save', { id: report.id, path, ...(await prepare()) });
    toast(t('Response saved'), {
      kind: 'ok',
      description: note ? `${path}. ${note}` : path,
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  } catch (error) {
    toastError(t("Couldn't save the response"), error);
  }
}

export const saveRaw = (report: SendReport) => save(report, fileNameFor(report), () => ({}));

const ENDINGS = { jsonpath: 'json', jq: 'json', xpath: 'txt' };

export function saveMenu(
  report: SendReport,
  response: ResponseView,
  body: Body | null,
): MenuEntry[] {
  const name = fileNameFor(report);
  const base = name.replace(/\.[^.]*$/, '');
  const language = body?.wanted.xpath !== null ? 'xpath' : body?.wanted.view.filter?.language;
  // Several jq results concatenated only make a readable file when each is on its own line.
  const isLines = language === 'jq' && body?.results !== 1;
  const shown = (): Promise<Extra> | Extra => {
    if (!body) return {};
    const { view } = body.wanted;
    if (body.isFromView) return { view: isLines ? withoutIndent(view) : view };
    return body.text.whole().then((text) => ({ text }));
  };
  const isPretty = body?.info.pretty || (body && !body.isFromView);
  return [
    { label: t('Raw body…'), onSelect: () => void saveRaw(report) },
    body?.results != null && language
      ? {
          label: t('Filtered result…'),
          onSelect: () =>
            void save(report, `${base}-loc.${isLines ? 'jsonl' : ENDINGS[language]}`, shown),
        }
      : isPretty && {
          label: t('Formatted body…'),
          onSelect: () => void save(report, name, shown),
        },
    {
      label: t('Whole response with headers…'),
      onSelect: () => {
        const { head, hidden } = headOf(response);
        const note = hidden ? t('Secret header values are masked in the file.') : undefined;
        void save(report, `${base}.http`, () => ({ head }), note);
      },
    },
  ];
}

/** Status line and headers. Values matching a secret variable are not written to the file. */
export function headOf({ version, status, reason, headers }: ResponseView) {
  const lines = headers.map(({ name, value, secret }) => `${name}: ${secret ? '••••••••' : value}`);
  return {
    head: [`${version} ${status} ${reason}`.trimEnd(), ...lines, '', ''].join('\r\n'),
    hidden: headers.some(({ secret }) => secret),
  };
}
