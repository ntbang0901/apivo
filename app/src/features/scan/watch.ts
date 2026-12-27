import type { Doc } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { docOf, type OpenDoc, useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';
import { addSaveGuard } from '@/state/saveGuards';
import { useSession } from '@/state/session';
import { bringBack, setFound, useScan } from './state';

/** Đợi một nhịp để việc lưu và việc đổi file cùng lúc chỉ xét một lần. */
const DELAY = 300;
const timers = new Map<string, ReturnType<typeof setTimeout>>();

const isBlocking = () => useScan.getState().settings?.mode === 'block';

/**
 * Bình thường chỉ nhắc về thứ đã nằm trong file. Khi chặn thì xét cả bản đang gõ, vì nó sắp được
 * ghi.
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
    // Vừa gõ thêm trong lúc xét.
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

/** Lần đọc mức xử lý mới nhất, để việc lưu đợi nó xong chứ không đoán. */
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

/** Ở mức chặn, bản còn bí mật không được ghi vào file. */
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
