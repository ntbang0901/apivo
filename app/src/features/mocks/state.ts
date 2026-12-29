import { create } from 'zustand';
import type { MockRunning } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { activeItem, openItem, openNewRequest } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { scenarioFile } from './code/files';

export type MockSection =
  'addresses' | 'code' | 'state' | 'scenarios' | 'log' | 'runs' | 'settings';

/** The run whose log is shown, and the call selected in it. */
export interface Looking {
  run: number | null;
  seq: number | null;
}

export const useMocks = create<{
  running: MockRunning[];
  sections: Record<string, MockSection>;
  looking: Record<string, Looking>;
  /** The mock being renamed in the sidebar. */
  renaming: string | null;
  /** The open code file of each mock. */
  files: Record<string, string>;
  /** The line to draw the eye to in the code pane, cleared once reached. */
  line: { mock: string; line: number } | null;
  /** The past run whose state is being viewed. */
  stateRuns: Record<string, number>;
}>(() => ({
  running: [],
  sections: {},
  looking: {},
  renaming: null,
  files: {},
  line: null,
  stateRuns: {},
}));

export async function refresh(): Promise<void> {
  if (!useSession.getState().workspace) return;
  const isHere = whileHere();
  try {
    const running = await call('mock.state', {});
    if (isHere()) useMocks.setState({ running });
  } catch {
    // The current list is still usable, and the next event or returning to the window asks again.
  }
}

export const useRunningMock = (mock: string): MockRunning | undefined =>
  useMocks(({ running }) => running.find((one) => one.mock === mock));

export const runningMock = (mock: string): MockRunning | undefined =>
  useMocks.getState().running.find((one) => one.mock === mock);

export function showSection(mock: string, section: MockSection): void {
  useMocks.setState(({ sections }) => ({ sections: { ...sections, [mock]: section } }));
}

export function look(mock: string, some: Partial<Looking>): void {
  useMocks.setState(({ looking }) => ({
    looking: { ...looking, [mock]: { run: null, seq: null, ...looking[mock], ...some } },
  }));
}

/** Opens the Code section at a file, and at a line when known. */
export function showCode(mock: string, file: string, line?: number): void {
  useMocks.setState((state) => ({
    files: { ...state.files, [mock]: file },
    line: line ? { mock, line } : state.line,
  }));
  showSection(mock, 'code');
}

export function showState(mock: string, run: number | null): void {
  useMocks.setState(({ stateRuns }) => {
    const { [mock]: _, ...others } = stateRuns;
    return { stateRuns: run === null ? others : { ...others, [mock]: run } };
  });
  showSection(mock, 'state');
}

/** Tries an address of the mock, running it first if needed. */
export async function trySend(mock: string, method: string, path: string): Promise<void> {
  if (!runningMock(mock)) await startMock(mock);
  const url = runningMock(mock)?.url;
  if (url) openRequestTo(`${url}${path}`, /^[A-Z]+$/.test(method) ? method : 'GET');
}

/** Opens the mock page at the log row of one call. */
export function showCall(mock: string, run: number, seq: number): void {
  look(mock, { run, seq });
  showSection(mock, 'log');
  openItem(mock);
}

export async function startMock(mock: string, lan = false): Promise<void> {
  const running = await attempt(t('Could not run the mock'), () =>
    call('mock.start', { mock, lan }),
  );
  if (!running) return;
  // A new run shows its own log.
  look(mock, { run: running.run, seq: null });
  // The open mock page already has a banner saying this.
  if (running.busy && activeItem() !== mock) {
    const { port, holder } = running.busy;
    toast(
      holder
        ? t('Port {port} is used by {holder}, so the mock runs on {actual}', {
            port,
            holder,
            actual: running.port,
          })
        : t('Port {port} is busy, so the mock runs on {actual}', { port, actual: running.port }),
      { kind: 'warn', timeout: 8_000 },
    );
  }
  await refresh();
}

export async function stopMock(mock: string): Promise<void> {
  await attempt(t('Could not stop the mock'), () => call('mock.stop', { mock }));
  await refresh();
}

export const toggleMock = (mock: string): Promise<void> =>
  runningMock(mock) ? stopMock(mock) : startMock(mock);

export async function useScenario(mock: string, scenario: string): Promise<void> {
  // A mock runs the saved version, so an added or edited scenario must be saved before use.
  if (docOf(mock)?.dirty && (await save(mock)) === null) return;
  await attempt(t('Could not switch the scenario'), () => call('mock.use', { mock, scenario }));
  await refresh();
}

/** Renaming writes the file, so pending edits have to reach it first. `true` once renamed. */
export async function renameScenario(mock: string, from: string, to: string): Promise<boolean> {
  if (docOf(mock)?.dirty && (await save(mock)) === null) return false;
  const done = await attempt(t('Could not rename the scenario'), async () => {
    await call('mock.renameScenario', { mock, from, to });
    return true;
  });
  if (!done) return false;
  useMocks.setState(({ files }) =>
    files[mock] === scenarioFile(from) ? { files: { ...files, [mock]: scenarioFile(to) } } : {},
  );
  await refresh();
  return true;
}

export const copyUrl = (url: string): Promise<void> => copyText(url, t('URL copied'), url);

/** A draft request calling straight into the mock, to try at once. */
export function openRequestTo(url: string, method = 'GET'): void {
  openNewRequest({ method, url });
}

export const mockIds = (): string[] => useTree.getState().mocks;

// A command line mock tells the app nothing, so ask again when the window is looked at.
window.addEventListener('focus', () => void refresh());
onEngine('mocksChanged', () => void refresh());
onEngine('resync', () => void refresh());
onEngine('mockCalls', ({ run, rows, counts }) => {
  // Code failing on the first call is reported by nothing else.
  if (rows.some((row) => row.kind === 'script' && row.method === 'error')) void refresh();
  useMocks.setState(({ running }) => ({
    running: running.map((one) => (one.run === run ? { ...one, counts } : one)),
  }));
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useMocks.setState({
    running: [],
    sections: {},
    looking: {},
    renaming: null,
    files: {},
    line: null,
    stateRuns: {},
  });
  if (workspace) void refresh();
});
