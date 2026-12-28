import { whileHere } from '@/engine/client';
import { t } from '@/i18n';

const writing = new Map<string, Promise<unknown>>();

/** Workspace vừa mở có thể có phần tử cùng ID, nên không được ghi nhầm vào đó. */
export function mustBeHere(isHere: () => boolean): void {
  if (!isHere()) throw new Error(t('You switched to another workspace before the app could save'));
}

/**
 * Các lần app ghi vào cùng một file phải lần lượt. Chen nhau thì lần sau thấy file khác với lúc nó
 * đọc, và tưởng có người sửa file từ ngoài.
 */
export function inTurn<T>(id: string, work: (isHere: () => boolean) => Promise<T>): Promise<T> {
  const isHere = whileHere();
  const start = () => {
    mustBeHere(isHere);
    return work(isHere);
  };
  const before = writing.get(id) ?? Promise.resolve();
  const mine = before.then(start, start);
  writing.set(id, mine);
  const done = () => {
    if (writing.get(id) === mine) writing.delete(id);
  };
  mine.then(done, done);
  return mine;
}
