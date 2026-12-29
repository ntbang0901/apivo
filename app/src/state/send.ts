import { create } from 'zustand';
import type { Compose, Outgoing, SendReport } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { keepApart } from './apart';
import { docOf, useDocs } from './docs';
import { onEngine } from './events';
import { passGates } from './gates';
import type { TabData } from './tabs';
import { isItem } from './tree';
import { trials } from './trials';
import { activeEnvironment } from './variables';

interface Sending {
  /** Tên của lần gửi, để hủy đúng lần này. */
  send: string;
  startedAt: number;
  /** `máy:cổng` đang mở kết nối tới, `null` là đã nối được và đợi trả lời. Chưa có khi còn chuẩn bị. */
  connecting?: string | null;
  /** Tên những kho bí mật ngoài đang được đợi trả giá trị. */
  stores?: string[];
}

/** Response đang về của một lần gửi, đã có header. */
export interface Receiving {
  send: string;
  /** Tên của response trong bộ nhớ. */
  id: string;
  /** Đổi khi server được hỏi lại, phần đã đọc trước đó bỏ đi. */
  turn: number;
  bytes: number;
  events: number;
  /** Đã nhận xong, chỉ còn chờ script sau response. */
  done: boolean;
}

interface Sends {
  sending: Record<string, Sending>;
  receiving: Record<string, Receiving>;
  reports: Record<string, SendReport>;
}

/** Lần gửi đang chạy và kết quả gần nhất của từng request đang mở. */
export const useSends = create<Sends>(() => ({ sending: {}, receiving: {}, reports: {} }));

/** Người dùng có thể đã sang workspace khác trong lúc đợi trả lời. */
const change = keepApart(useSends.getState, (sends) => useSends.setState(sends));

/** Lần gửi nào là của tab nào. Request chưa lưu không có cách khác để tìm lại từ console. */
const tabs = new Map<string, { id: string; workspace: string | null }>();
export const tabOfSend = (send: string): string | undefined => tabs.get(send)?.id;

type Carried = (from: string, to: string) => void;
const carried = new Set<Carried>();
/** Tính năng giữ thêm thứ gì theo tab thì nghe ở đây để chuyển theo khi nháp được lưu. */
export const onCarry = (move: Carried): void => {
  carried.add(move);
};
export const carry = (from: string, to: string): void => {
  for (const move of carried) move(from, to);
};

/** `map` with the entry of `from` moved to `to`. */
function rekeyed<T>(map: Record<string, T>, from: string, to: string): Record<string, T> {
  const { [from]: moved, ...rest } = map;
  return moved ? { ...rest, [to]: moved } : map;
}

// A draft saved while sending takes that send with it, so it can still be seen and stopped.
onCarry((from, to) => {
  for (const tab of tabs.values()) if (tab.id === from) tab.id = to;
  useSends.setState(({ sending, receiving }) => ({
    sending: rekeyed(sending, from, to),
    receiving: rekeyed(receiving, from, to),
  }));
});

/** Việc không đi qua `sendRequest` mà vẫn ghi ra console, ví dụ một phiên nối hay một lời gọi gRPC. */
export const noteSend = (send: string, tab: string): void => {
  tabs.set(send, { id: tab, workspace: currentWorkspace() });
};

/** Request như lúc gửi của kết quả gần nhất ở từng tab, vì người dùng có thể đã sửa tiếp. */
const sent = new Map<string, { report: string; request: Compose }>();

// A request can carry a body of tens of MB. When its tab is reopened, history already says what was sent.
useDocs.subscribe(({ docs }) => {
  for (const id of sent.keys()) if (!docs[id]) sent.delete(id);
});

/** `null` khi kết quả đang hiện không phải do tab này vừa gửi, ví dụ mở lại từ lịch sử. */
export function sentRequest(id: string, report: SendReport): Compose | null {
  const last = sent.get(id);
  return last?.report === report.id ? last.request : null;
}

/** Nơi mục đang mở ở tab này lấy biến, xác thực, script. */
export function placeOf(id: string): Omit<Outgoing, 'doc'> {
  const open = docOf(id);
  const environment = activeEnvironment();
  const tried = trials();
  return {
    ...(Object.keys(tried).length ? { trials: tried } : {}),
    ...(open?.saved ? { item: id } : { draft: id }),
    ...(open?.parent ? { parent: open.parent } : {}),
    ...(environment ? { environment } : {}),
  };
}

/** Mục đang soạn, loại nào cũng được, kể cả khi chưa lưu. */
export function outgoingOf(id: string): Outgoing | null {
  const doc = docOf(id)?.doc;
  return doc && isItem(doc.kind) ? { doc, ...placeOf(id) } : null;
}

/** `null` khi đó không phải request HTTP. */
export function composed({ doc, ...place }: Outgoing): Compose | null {
  if (doc.kind !== 'request') return null;
  const { kind: _, ...request } = doc;
  return { doc: request, ...place };
}

/** Request đang soạn ở dạng phần ruột cần, kể cả khi chưa lưu. */
export function composeOf(id: string): Compose | null {
  const outgoing = outgoingOf(id);
  return outgoing && composed(outgoing);
}

/** History is recorded under the ID at send time, so a draft saved since then has to move it. */
export async function adoptHistory(send: string, draft: string | null | undefined): Promise<void> {
  const to = tabOfSend(send);
  if (!draft || !to || to === draft) return;
  await call('history.adopt', { from: draft, to }).catch(() => {});
}

type Prepare = (id: string, report: SendReport) => Promise<unknown>;
const preparing = new Set<Prepare>();
/** Việc nên xong trước khi kết quả hiện ra, để cả khung đổi một lần thay vì trống rồi mới có chữ. */
export const onAnswer = (prepare: Prepare): void => {
  preparing.add(prepare);
};

/** Lâu hơn chừng này thì cứ hiện kết quả, phần còn thiếu tới sau. */
const PREPARE_MOST = 200;

async function prepare(id: string, report: SendReport): Promise<void> {
  if (!preparing.size) return;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const enough = new Promise((done) => {
    timer = setTimeout(done, PREPARE_MOST);
  });
  const work = Promise.allSettled([...preparing].map((one) => one(id, report)));
  await Promise.race([work, enough]);
  clearTimeout(timer);
}

/** Đang hỏi người dùng trước khi gửi, nên bấm gửi lần nữa không mở thêm hộp thoại. */
const asking = new Set<string>();

async function ready(id: string): Promise<Compose | null> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'request' || asking.has(id)) return null;
  const isHere = whileHere();
  asking.add(id);
  try {
    const passed = await passGates({ send: outgoing });
    return passed && isHere() ? composed({ ...outgoing, ...passed }) : null;
  } finally {
    asking.delete(id);
  }
}

/** `null` khi không có gì được gửi: tab không phải request, hoặc người dùng đổi ý lúc được hỏi. */
export async function sendRequest(id: string): Promise<SendReport | null> {
  const request = await ready(id);
  if (!request) return null;
  // Bấm gửi lần nữa là bỏ lần đang chạy.
  await cancelSend(id);
  const send = crypto.randomUUID();
  const workspace = currentWorkspace();
  const isHere = whileHere();
  tabs.set(send, { id, workspace });
  /** The tab holding this send, which changes when a draft is saved midway. */
  const at = () => tabs.get(send)?.id ?? id;
  useSends.setState(({ sending }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
  }));
  try {
    const report = await call('request.send', { send, request });
    if (docOf(at())) sent.set(at(), { report: report.id, request });
    await prepare(at(), report);
    change(workspace, (sends) =>
      sends.sending[at()]?.send === send
        ? { ...sends, reports: { ...sends.reports, [at()]: report } }
        : sends,
    );
    return report;
  } finally {
    flowing.delete(send);
    change(workspace, (sends) => {
      if (sends.sending[at()]?.send !== send) return sends;
      const { [at()]: _, ...sending } = sends.sending;
      const { [at()]: __, ...receiving } = sends.receiving;
      return { ...sends, sending, receiving };
    });
    if (isHere()) await adoptHistory(send, request.draft);
  }
}

export async function cancelSend(id: string): Promise<void> {
  const current = useSends.getState().sending[id];
  if (current) await call('request.cancel', { send: current.send });
}

/**
 * Người dùng bấm dừng. Đang nhận thì giữ phần đã có như một response, còn lại thì hủy cả lần gửi.
 */
export async function stopSend(id: string): Promise<void> {
  const current = useSends.getState().receiving[id];
  if (current && !current.done) await call('request.stop', { send: current.send });
  else await cancelSend(id);
}

/** Những lần gửi của cửa sổ này đang có body về, ở mọi workspace. */
const flowing = new Set<string>();

/** Cửa sổ sắp mất thì không còn ai bấm dừng được nữa, mà server có thể không bao giờ đóng. */
export async function stopReceiving(): Promise<void> {
  await Promise.all([...flowing].map((send) => call('request.stop', { send }).catch(() => {})));
}

function advance(send: string, step: (current: Sending) => Partial<Sending>): void {
  const tab = tabs.get(send);
  if (!tab) return;
  change(tab.workspace, (sends) => {
    const current = sends.sending[tab.id];
    if (current?.send !== send) return sends;
    const next = { ...current, ...step(current) };
    return { ...sends, sending: { ...sends.sending, [tab.id]: next } };
  });
}

onEngine('sending', ({ send, connecting }) => advance(send, () => ({ connecting })));

/** The stores still being waited for, after one starts or finishes being read. */
export function storesAfter(stores: string[], store: string, done: boolean): string[] {
  const at = stores.indexOf(store);
  return done ? stores.filter((_, index) => index !== at) : [...stores, store];
}

onEngine('readingStore', ({ send, store, done }) =>
  advance(send, ({ stores = [] }) => ({ stores: storesAfter(stores, store, done) })),
);

onEngine('receiving', ({ send, id, turn, bytes, events, done }) => {
  const tab = tabs.get(send);
  if (!tab) return;
  if (done) flowing.delete(send);
  else flowing.add(send);
  change(tab.workspace, (sends) =>
    sends.sending[tab.id]?.send === send
      ? {
          ...sends,
          receiving: { ...sends.receiving, [tab.id]: { send, id, turn, bytes, events, done } },
        }
      : sends,
  );
});

export function showReport(id: string, report: SendReport): void {
  useSends.setState(({ reports }) => ({ reports: { ...reports, [id]: report } }));
}

/** Tên của kết quả đang hiện trong một tab. Với tab của request thì đó là ID của nó. */
export const reportKey = ({ type, id }: TabData): string =>
  type === 'item' ? id : `${type} ${id}`;

/** Kết quả hiện ngoài khung soạn thì phải nhớ nó là của request nào. */
const requests = new Map<string, string>();

/** Request đã cho ra kết quả hiện dưới tên này. */
export const requestOf = (key: string): string => requests.get(key) ?? key;

/** Hiện một kết quả ở nơi khác, ví dụ trong một lần chạy collection. */
export function showReportOf(key: string, request: string | null, report: SendReport): void {
  requests.set(key, request ?? '');
  showReport(key, report);
}

/** Chạy lại script sau khi nhận với response đang hiện. Request không được gửi lại. */
export async function retestRequest(id: string): Promise<SendReport | null> {
  const request = composeOf(id);
  const before = useSends.getState().reports[id];
  if (!request || !before) return null;
  const workspace = currentWorkspace();
  const report = await call('request.retest', { request, report: before });
  // Trong lúc đợi, người dùng có thể đã gửi lại hoặc xem một lần gửi khác.
  change(workspace, (sends) =>
    sends.reports[id] === before
      ? { ...sends, reports: { ...sends.reports, [id]: report } }
      : sends,
  );
  return report;
}

export function clearReport(id: string): void {
  requests.delete(id);
  useSends.setState(({ reports: { [id]: _, ...reports } }) => ({ reports }));
}
