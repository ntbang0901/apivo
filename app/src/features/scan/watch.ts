import type { Doc } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { docOf, type OpenDoc, useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';
import { addSaveGuard } from '@/state/saveGuards';
import { useSession } from '@/state/session';
import { bringBack, setFound, useScan } from './state';

/** Waits a tick so a save and a file change at once are considered once. */
const DELAY = 300;
const timers = new Map<string, ReturnType<typeof setTimeout>>();

const isBlocking = () => useScan.getState().settings?.mode === 'block';

/**
 * Normally only reminds about what is already in a file. When blocking, the text being typed is checked too,
 * since it is about to be written.
 */
function isWatched(open: OpenDoc): boolean {
  return Boolean(useScan.getState().settings?.active) && (open.saved !== null || isBlocking());
}

async function check(id: string): Promise<void> {
  const open = docOf(id);
  if (!open || !isWatched(open)) return setFound(id, []);
  const isHere = whileHere();
  const { doc } = open;
  try {
    const { findings, problem } = await call('scan.check', { items: [{ id, doc }] });
    if (!isHere()) return;
    useScan.setState({ problem });
    setFound(id, findings);
    // More was typed while checking.
    if (findings.length && docOf(id)?.doc !== doc) schedule(id);
  } catch (error) {
    if (isHere()) useScan.setState({ problem: errorMessage(error) });
  }
}

function schedule(id: string): void {
  clearTimeout(timers.get(id));
  timers.set(
    id,
    setTimeout(() => {
      timers.delete(id);
      void check(id);
    }, DELAY),
  );
}

const checkAll = () => Object.keys(useDocs.getState().docs).forEach(schedule);

let reading: Promise<void> = Promise.resolve();

/** The newest read of the handling level, so saving waits for it instead of guessing. */
export function readSettings(): Promise<void> {
  reading = read();
  return reading;
}

async function read(): Promise<void> {
  if (!useSession.getState().workspace) return;
  const isHere = whileHere();
  try {
    const settings = await call('scan.settings');
    if (!isHere()) return;
    useScan.setState({ settings, problem: null });
    checkAll();
  } catch (error) {
    if (isHere()) useScan.setState({ problem: errorMessage(error) });
  }
}

/** In block mode a version still holding a secret is not written to file. */
async function allows(id: string, doc: Doc, old?: Doc): Promise<boolean> {
  await reading;
  if (!isBlocking()) return true;
  const { findings } = await call('scan.check', { items: [{ id, doc }] });
  if (!findings.length) return true;
  if (old) {
    const before = await call('scan.check', { items: [{ id, doc: old }] });
    return findings.length <= before.findings.length;
  }
  bringBack(findings);
  setFound(id, findings);
  return false;
}

export function startScanWatch(): void {
  addSaveGuard(allows);
  useDocs.subscribe(({ docs }, before) => {
    const { found } = useScan.getState();
    for (const open of Object.values(docs)) {
      const old = before.docs[open.id];
      const isNewInFile = open.saved?.revision !== old?.saved?.revision;
      const isTyped = open.doc !== old?.doc && (isBlocking() || Boolean(found[open.id]));
      if (isNewInFile || isTyped) schedule(open.id);
    }
  });
  useSession.subscribe(({ workspace }, before) => {
    if (workspace?.id === before.workspace?.id) return;
    useScan.setState({ settings: null, found: {}, problem: null, later: new Set() });
    void readSettings();
  });
  onEngine('scanChanged', () => void readSettings());
  void readSettings();
}
