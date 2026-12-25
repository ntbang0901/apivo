import type { SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { docOf } from '@/state/docs';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { nearestScope, scopeName } from '../parts/secrets';
import { send } from '../request/UrlBar';

/** Những điều nên biết về lần gửi, và nút khai báo từng biến còn thiếu. */
export function Warnings({ id, report }: { id: string; report: SendReport }) {
  const { warnings, missingVariables } = report;
  if (!warnings.length) return null;
  return (
    <Banner
      kind="warn"
      actions={missingVariables.slice(0, MOST).map((name) => (
        <Button key={name} size="sm" onClick={() => void declare(id, name)}>
          {t('Khai báo {name}', { name })}
        </Button>
      ))}
    >
      {warnings.map((warning) => (
        <div key={warning}>{sentence(warning)}</div>
      ))}
    </Banner>
  );
}

const MOST = 3;

async function declare(id: string, name: string): Promise<void> {
  const scope = nearestScope(nodeOf(id) ? id : (docOf(id)?.parent ?? null));
  const value = await ask({
    title: t('Khai báo biến {name}', { name }),
    label: t('Giá trị trong {scope}', { scope: scopeName(scope) }),
    submitLabel: t('Khai báo'),
  });
  if (value === null) return;
  const done = await attempt(t('Chưa khai báo được'), async () => {
    await call('variables.set', { scope, name, value, secret: false });
    return true;
  });
  if (!done) return;
  toast(t('Đã khai báo {{{name}}}', { name }), {
    kind: 'ok',
    action: { label: t('Gửi lại'), run: () => void send(id) },
  });
}
