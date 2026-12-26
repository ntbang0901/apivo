import { create } from 'zustand';
import type { Compose, KeepBody, LargeBody, SendReport } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { keepApart } from '@/state/apart';
import { docOf } from '@/state/docs';
import { examplesIn } from '@/state/examples';
import { showInTree } from '@/state/links';
import { composeOf, sentRequest, useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { addExample, suggestExampleName } from '../parts/examples';
import { attempt } from '../parts/items';
import { reasonOf } from './reasons';

/** Ví dụ vừa lưu từ kết quả `report`. */
export interface Saved {
  report: string;
  example: string;
  masked: number;
  bodyDropped: boolean;
}

interface Saves {
  busy: Record<string, true>;
  /** Theo ID của request. */
  done: Record<string, Saved>;
}

export const useSaves = create<Saves>(() => ({ busy: {}, done: {} }));
const change = keepApart(useSaves.getState, (saves) => useSaves.setState(saves));

export const forgetSaved = (id: string): void =>
  change(currentWorkspace(), (saves) => {
    const { [id]: _, ...done } = saves.done;
    return { ...saves, done };
  });

/** Request như lúc gửi. Kết quả mở lại từ lịch sử thì request nằm ở dòng lịch sử đó. */
async function requestOf(id: string, report: SendReport): Promise<Compose | null> {
  const now = composeOf(id);
  const sent = sentRequest(id, report);
  if (sent || !now || report.history === null) return sent ?? now;
  const { doc } = await call('history.request', { id: report.history });
  return { ...now, doc };
}

/** Lưu response đang hiện thành ví dụ của request, bí mật được che trước khi ghi. */
export async function saveAsExample(id: string): Promise<void> {
  const report = useSends.getState().reports[id];
  const response = report?.response;
  if (!response || useSaves.getState().busy[id]) return;
  const workspace = currentWorkspace();
  change(workspace, (saves) => ({ ...saves, busy: { ...saves.busy, [id]: true } }));
  const saved = await attempt(t('Chưa lưu được ví dụ'), () => save(id, report)).finally(() =>
    change(workspace, (saves) => {
      const { [id]: _, ...busy } = saves.busy;
      return { ...saves, busy };
    }),
  );
  if (!saved) return;
  change(workspace, (saves) => ({ ...saves, done: { ...saves.done, [id]: saved } }));
  if (workspace === currentWorkspace()) showInTree(id, saved.example);
}

async function save(id: string, report: SendReport): Promise<Saved | null> {
  const { response } = report;
  const isHere = whileHere();
  const request = await requestOf(id, report);
  if (!response || !request) return null;
  const name = suggestExampleName(
    response.status,
    response.reason || reasonOf(response.status),
    examplesIn(docOf(id)),
  );
  const make = (keep?: KeepBody) =>
    call('example.make', { report: report.id, response, request, name, ...(keep && { keep }) });
  let made = await make();
  if (made.large) {
    const keep = await askLarge(made.large);
    if (!keep) return null;
    made = await make(keep);
  }
  const { example, masked, bodyDropped } = made;
  if (!example) return null;
  if (!isHere() || !(await addExample(id, example))) {
    if (isHere()) return null;
    throw new Error(
      t('Bạn đã sang workspace khác trước khi lưu xong. Quay lại đó rồi lưu lần nữa.'),
    );
  }
  return { report: report.id, example: example.id, masked, bodyDropped };
}

const askLarge = (body: LargeBody): Promise<KeepBody | undefined> =>
  openDialog<KeepBody>((close) => <Large body={body} close={close} />);

function Large({ body, close }: { body: LargeBody; close: (keep?: KeepBody) => void }) {
  return (
    <Dialog
      title={t('Body nặng {size}, giữ bao nhiêu?', { size: formatBytes(body.size) })}
      description={t(
        'Ví dụ nằm trong file của request. Giữ cả body thì file nặng theo, và Git giữ nó mãi trong lịch sử. Không giữ cả thì sau này chỉ so được mã và header với ví dụ này.',
      )}
      submitLabel={
        body.binary
          ? t('Không giữ body')
          : t('Chỉ giữ {size} đầu', { size: formatBytes(body.head) })
      }
      extra={<Button onClick={() => close('whole')}>{t('Giữ cả body')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('head')}
    />
  );
}
