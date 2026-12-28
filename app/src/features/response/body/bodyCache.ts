/**
 * Body đã đọc, để mở lại khung là có chữ ngay. Khung đang vẽ tự giữ body của nó, nên bỏ ở đây không bao
 * giờ làm mất chữ trên màn hình.
 */
import { reportKey, useSends } from '@/state/send';
import { onSlack } from '@/state/slack';
import { allTabs, useTabs } from '@/state/tabs';
import type { Body } from './useBody';

const KEPT = 40;
/** Số ký tự. Chữ có dấu tốn hai byte mỗi ký tự, và khung chữ giữ thêm mỗi dòng một chuỗi. */
const KEPT_LENGTH = 16 * 1024 * 1024;

const cache = new Map<string, Body>();

export const cachedBody = (key: string): Body | undefined => cache.get(key);

export function rememberBody(key: string, body: Body): void {
  cache.delete(key);
  // Đọc xong thì tab có thể đã đóng hay đã gửi lại, lúc đó không còn gì để bỏ nó đi nữa.
  if (!isWanted(body.wanted.view.id)) return;
  cache.set(key, body);
  let total = 0;
  for (const { text } of cache.values()) total += text.length;
  // Cái vừa đọc đứng cuối nên còn lại, dù một mình nó đã vượt mức.
  for (const [oldest, { text }] of cache) {
    if (cache.size <= 1 || (cache.size <= KEPT && total <= KEPT_LENGTH)) break;
    cache.delete(oldest);
    total -= text.length;
  }
}

export const dropBodies = (): void => cache.clear();

/** Lúc rảnh chỉ giữ chừng này ký tự. Body cỡ thường mà phải đọc lại thì khung trống một nhịp. */
const IDLE_LENGTH = 4 * 1024 * 1024;

onSlack(() => {
  let left = IDLE_LENGTH;
  for (const [key, { text }] of [...cache].reverse()) {
    if (text.length > left) cache.delete(key);
    else left -= text.length;
  }
});

/** Response được đọc trước khi hiện ra, và tab sẽ hiện nó. */
const expected = new Map<string, string>();

export const expectBody = (report: string, tab: string): void => {
  expected.set(report, tab);
};

/** Có tab đang xem response này, hay sắp hiện nó khi lần gửi xong. */
function isWanted(report: string): boolean {
  const { reports, sending } = useSends.getState();
  const next = expected.get(report);
  return allTabs()
    .map(reportKey)
    .some((key) => reports[key]?.id === report || (key === next && key in sending));
}

function release(): void {
  const { sending } = useSends.getState();
  for (const [report, tab] of expected) if (!(tab in sending)) expected.delete(report);
  for (const [key, body] of cache) if (!isWanted(body.wanted.view.id)) cache.delete(key);
}

useSends.subscribe(({ reports, sending }, before) => {
  if (reports !== before.reports || sending !== before.sending) release();
});

useTabs.subscribe(({ model }, before) => {
  if (model !== before.model) release();
});
