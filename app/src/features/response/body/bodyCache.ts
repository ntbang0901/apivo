/**
 * Body đã đọc, để mở lại khung là có chữ ngay. Khung đang vẽ tự giữ body của nó, nên bỏ ở đây không bao
 * giờ làm mất chữ trên màn hình.
 */
import { reportKey, useSends } from '@/state/send';
import { onSlack } from '@/state/slack';
import { allTabs, useTabs } from '@/state/tabs';
import type { Body } from './useBody';

const KEPT = 8;
/** Số ký tự. Chữ có dấu tốn hai byte mỗi ký tự, và khung chữ giữ thêm mỗi dòng một chuỗi. */
const KEPT_LENGTH = 16 * 1024 * 1024;

const cache = new Map<string, Body>();

export const cachedBody = (key: string): Body | undefined => cache.get(key);

export function rememberBody(key: string, body: Body): void {
  cache.delete(key);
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

/** Body nhỏ giữ lại: đọc lại chúng làm khung trống một nhịp mà chẳng bớt được bao nhiêu. */
const SMALL = 1024 * 1024;

onSlack(() => {
  for (const [key, { text }] of cache) if (text.length > SMALL) cache.delete(key);
});

/** Bỏ body của một response không còn tab nào đang xem. */
function release(report: string): void {
  const { reports } = useSends.getState();
  if (allTabs().some((tab) => reports[reportKey(tab)]?.id === report)) return;
  for (const [key, body] of cache) if (body.wanted.view.id === report) cache.delete(key);
}

useSends.subscribe(({ reports }, { reports: before }) => {
  if (reports === before) return;
  for (const [key, old] of Object.entries(before)) {
    if (reports[key]?.id !== old.id) release(old.id);
  }
});

useTabs.subscribe(({ model }, { model: before }) => {
  if (model === before) return;
  const open = new Set(allTabs(model).map(reportKey));
  const { reports } = useSends.getState();
  for (const key of allTabs(before).map(reportKey)) {
    const report = open.has(key) ? undefined : reports[key];
    if (report) release(report.id);
  }
});
