import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { retestRequest } from '@/state/send';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { undoable } from '../parts/undo';

/**
 * Ghi vào script một mẫu bảng dựng từ response đang hiện, rồi chạy lại script để thấy ngay bảng đó.
 * Request không được gửi lại.
 */
export async function addSampleTable(id: string, report: string): Promise<void> {
  const isHere = whileHere();
  const script = await attempt(t("Couldn't build the sample table"), () =>
    call('visualizer.sample', { id: report, name: t('Name'), value: t('Value') }),
  );
  if (!isHere()) return;
  const open = docOf(id);
  if (!script || open?.doc.kind !== 'request') return;
  const before = open.doc.scripts.afterResponse ?? '';
  // Đặt trong khối riêng để không đụng tên với những gì script đã khai.
  const after = before.trim() ? `${before.trimEnd()}\n\n{\n${script}}\n` : script;
  const write = (afterResponse: string) =>
    editDoc<'request'>(id, (doc) => ({ ...doc, scripts: { ...doc.scripts, afterResponse } }));
  write(after);
  undoable(t('Added a table template to the post-response script'), () => write(before));
  const next = await attempt(t("Couldn't run the script"), () => retestRequest(id));
  if (!next || !isHere()) return;
  if (next.visualizer) showSection('response', id, 'visualize');
  else
    toast(t("The table wasn't drawn, see the script error under Test results"), { kind: 'warn' });
}
