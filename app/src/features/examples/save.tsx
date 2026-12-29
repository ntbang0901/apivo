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

/** The example just saved from result `report`. */
export interface Saved {
  report: string;
  example: string;
  masked: number;
  bodyDropped: boolean;
}

interface Saves {
  busy: Record<string, true>;
  /** By request ID. */
  done: Record<string, Saved>;
}

export const useSaves = create<Saves>(() => ({ busy: {}, done: {} }));
const change = keepApart(useSaves.getState, (saves) => useSaves.setState(saves));

export const forgetSaved = (id: string): void =>
  change(currentWorkspace(), (saves) => {
    const { [id]: _, ...done } = saves.done;
    return { ...saves, done };
  });

/** The request as sent. For a result reopened from history, the request is in that history line. */
async function requestOf(id: string, report: SendReport): Promise<Compose | null> {
  const now = composeOf(id);
  const sent = sentRequest(id, report);
  if (sent || !now || report.history === null) return sent ?? now;
  const { doc } = await call('history.request', { id: report.history });
  return { ...now, doc };
}

/** Saves the shown response as an example of the request, with secrets masked before writing. */
export async function saveAsExample(id: string): Promise<void> {
  const report = useSends.getState().reports[id];
  const response = report?.response;
  if (!response || useSaves.getState().busy[id]) return;
  const workspace = currentWorkspace();
  change(workspace, (saves) => ({ ...saves, busy: { ...saves.busy, [id]: true } }));
  const saved = await attempt(t("Couldn't save the example"), () => save(id, report)).finally(() =>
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
      t('You switched workspaces before it finished saving. Go back there and save again.'),
    );
  }
  return { report: report.id, example: example.id, masked, bodyDropped };
}

const askLarge = (body: LargeBody): Promise<KeepBody | undefined> =>
  openDialog<KeepBody>((close) => <Large body={body} close={close} />);

function Large({ body, close }: { body: LargeBody; close: (keep?: KeepBody) => void }) {
  return (
    <Dialog
      title={t('The body is {size}. How much should be kept?', { size: formatBytes(body.size) })}
      description={t(
        'Examples live in the request file. Keeping the whole body makes that file large, and Git keeps it in history forever. Without the whole body, only the status and headers can be compared with this example later.',
      )}
      submitLabel={
        body.binary
          ? t('Leave the body out')
          : t('Keep the first {size}', { size: formatBytes(body.head) })
      }
      extra={<Button onClick={() => close('whole')}>{t('Keep the whole body')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('head')}
    />
  );
}
