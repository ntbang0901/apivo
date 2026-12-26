import { beforeEach, expect, test, vi } from 'vitest';
import type { TerminalInfo, TerminalNews, TerminalPart } from '@/engine/api';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../../tests/engine';
import { opened } from '../../../tests/workspaces';
import { fillWorld } from '../../../tests/world';
import { closeTerminal, openTerminals, startTerminal, useTerminals } from './sessions';

const { confirm, drawn } = vi.hoisted(() => ({
  confirm: vi.fn(async () => true),
  drawn: [] as FakeScreen[],
}));
vi.mock('@/ui/dialogs', () => ({ confirm }));
vi.mock('./screen', () => ({ createScreen: (hooks: Hooks) => new FakeScreen(hooks) }));

interface Hooks {
  onType: (text: string) => void;
  onResize: (size: { cols: number; rows: number }) => void;
}

/** Màn hình ghi lại mọi việc được giao, thay cho xterm vốn cần trình duyệt thật. */
class FakeScreen {
  did: string[] = [];
  hooks: Hooks;
  constructor(hooks: Hooks) {
    this.hooks = hooks;
    drawn.push(this);
  }
  async write(bytes: Uint8Array, replay: boolean) {
    this.did.push(`${replay ? 'vẽ lại' : 'vẽ'} ${new TextDecoder().decode(bytes)}`);
  }
  paste = (text: string) => this.did.push(`dán ${text}`);
  note = (text: string) => this.did.push(`nhắc ${text}`);
  reset = () => this.did.push('xóa hết');
  focus = () => {};
  hasFocus = () => false;
  dispose = () => this.did.push('bỏ');
}

/** Phần ruột giả: mỗi lần giao diện hỏi thì đợi tới khi test đưa tin. */
function world(known: TerminalInfo[] = []) {
  let count = 0;
  let answer: ((news: TerminalNews) => void) | null = null;
  const engine = fakeEngine({
    'terminal.list': () => known,
    'terminal.start': () => {
      const info = { id: `moi-${++count}`, name: 'zsh', busy: false };
      known.push(info);
      return info;
    },
    'terminal.read': () => new Promise((resolve) => (answer = resolve)),
    'terminal.close': ({ id, force }) =>
      force || !known.find((terminal) => terminal.id === id)?.busy,
  });
  const tell = async (news: Partial<TerminalNews>) => {
    await vi.waitFor(() => expect(answer).not.toBeNull());
    const resolve = answer;
    answer = null;
    resolve?.({ parts: [], gone: [], ...news });
    // Giao diện chỉ hỏi tiếp sau khi đã làm xong tin này.
    await vi.waitFor(() =>
      expect(answer !== null || !useTerminals.getState().sessions.length).toBe(true),
    );
  };
  return { ...engine, tell, seen: () => engine.paramsOf('terminal.read').at(-1)?.seen };
}

const part = (id: string, text: string, rest: Partial<TerminalPart> = {}): TerminalPart => ({
  id,
  name: 'zsh',
  data: btoa(text),
  next: text.length,
  lost: false,
  exit: null,
  ...rest,
});

const ids = () => useTerminals.getState().sessions.map(({ id }) => id);

beforeEach(() => {
  fillWorld();
  useSession.setState({ workspace: null });
  useSession.setState({ workspace: opened('w') });
  drawn.length = 0;
  confirm.mockClear();
});

test('mở lần đầu thì chạy một shell, mở lại thì dùng tiếp cái đang có', async () => {
  const engine = world();
  await openTerminals();
  await openTerminals();
  expect(ids()).toEqual(['moi-1']);
  expect(useTerminals.getState().active).toBe('moi-1');
  expect(engine.paramsOf('terminal.start')).toHaveLength(1);
});

test('chữ mới vào đúng màn hình, lần sau hỏi tiếp từ chỗ đã nhận', async () => {
  const engine = world();
  await openTerminals();
  await startTerminal();
  await engine.tell({ parts: [part('moi-2', 'hai', { next: 30 }), part('moi-1', 'mot')] });
  expect(drawn.map(({ did }) => did)).toEqual([['vẽ mot'], ['vẽ hai']]);
  expect(engine.seen()).toEqual({ 'moi-1': 3, 'moi-2': 30 });
});

test('terminal có từ trước khi tải lại trang được vẽ lại, chữ mới thì vẽ bình thường', async () => {
  const engine = world([{ id: 'cu', name: 'zsh', busy: false }]);
  await openTerminals();
  expect(engine.paramsOf('terminal.start')).toEqual([]);
  await engine.tell({ parts: [part('cu', 'truoc')] });
  await engine.tell({ parts: [part('cu', 'sau')] });
  expect(drawn[0]?.did).toEqual(['vẽ lại truoc', 'vẽ sau']);
});

test('mất một đoạn thì xóa màn hình rồi mới vẽ tiếp', async () => {
  const engine = world();
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', 'cuoi', { lost: true })] });
  expect(drawn[0]?.did).toEqual(['xóa hết', 'vẽ cuoi']);
});

test('gõ nhanh thì gửi lần lượt, gom những phím đến sau', async () => {
  let done = () => {};
  const engine = world();
  await openTerminals();
  const answers = fakeEngine({
    'terminal.write': () => new Promise((resolve) => (done = () => resolve(null))),
  });
  for (const key of ['g', 'i', 't']) drawn[0]?.hooks.onType(key);
  await vi.waitFor(() => expect(answers.calls).toHaveLength(1));
  done();
  await vi.waitFor(() => expect(answers.calls).toHaveLength(2));
  done();
  expect(answers.paramsOf('terminal.write').map(({ data }) => data)).toEqual(['g', 'it']);
  expect(engine.paramsOf('terminal.write')).toEqual([]);
});

test('gõ exit thì terminal tự đóng, cái cuối cùng đóng thì khung cũng đóng', async () => {
  const engine = world();
  typeInTerminal('');
  await openTerminals();
  await startTerminal();
  expect(recall('drawer', null)).toBe('terminal');
  await engine.tell({ parts: [part('moi-2', 'tam biet', { exit: 0 })] });
  expect(ids()).toEqual(['moi-1']);
  expect(useTerminals.getState().active).toBe('moi-1');
  expect(engine.paramsOf('terminal.close')).toEqual([{ id: 'moi-2' }]);
  await engine.tell({ gone: ['moi-1'] });
  expect(ids()).toEqual([]);
  // Trống là đã đóng, còn `null` là chưa từng mở.
  expect(recall('drawer', null)).toBe('');
});

test('shell vừa mở đã hỏng thì giữ lại để người dùng đọc lỗi', async () => {
  const engine = world();
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', 'loi cau hinh', { exit: 127 })] });
  expect(ids()).toEqual(['moi-1']);
  expect(drawn[0]?.did.at(-1)).toMatch(/^nhắc .*127/);
});

test('đóng terminal đang chạy lệnh thì hỏi trước', async () => {
  const engine = world([{ id: 'ban', name: 'zsh', busy: true }]);
  await openTerminals();
  confirm.mockResolvedValueOnce(false);
  await closeTerminal('ban');
  expect(ids()).toEqual(['ban']);
  await closeTerminal('ban');
  expect(ids()).toEqual([]);
  expect(engine.paramsOf('terminal.close').map(({ force }) => force)).toEqual([
    undefined,
    undefined,
    true,
  ]);
});

test('sang workspace khác thì bỏ các màn hình cũ', async () => {
  world();
  await openTerminals();
  useSession.setState({ workspace: opened('khac') });
  expect(ids()).toEqual([]);
  expect(drawn[0]?.did).toEqual(['bỏ']);
});

test('gõ sẵn lệnh vào shell đang rảnh và không tự chạy', async () => {
  const engine = world();
  typeInTerminal('s1post run \\\n  "Sách"');
  await openTerminals();
  await engine.tell({ parts: [part('moi-1', '$ ')] });
  await vi.waitFor(() => expect(drawn[0]?.did).toEqual(['vẽ $ ', 'dán s1post run "Sách"']));
  expect(engine.paramsOf('terminal.write')).toEqual([]);
});

test('shell đang chạy lệnh hoặc đang gõ dở thì gõ vào terminal mới', async () => {
  const engine = world([{ id: 'ban', name: 'zsh', busy: true }]);
  await openTerminals();
  typeInTerminal('git status');
  await vi.waitFor(() => expect(ids()).toEqual(['ban', 'moi-1']));
  await engine.tell({ parts: [part('moi-1', '$ ')] });
  await vi.waitFor(() => expect(drawn[1]?.did.at(-1)).toBe('dán git status'));

  drawn[1]?.hooks.onType('rm -rf');
  typeInTerminal('git log');
  await vi.waitFor(() => expect(ids()).toEqual(['ban', 'moi-1', 'moi-2']));
  await engine.tell({ parts: [part('moi-2', '$ ')] });
  await vi.waitFor(() => expect(drawn[2]?.did.at(-1)).toBe('dán git log'));
  expect(drawn[0]?.did).toEqual([]);
});
