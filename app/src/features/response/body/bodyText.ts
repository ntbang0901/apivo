import type { ViewInfo, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';

/** Phần ruột gửi mỗi lần chừng này chữ, chữ làm ở giao diện cũng chia như vậy. */
const PART = 1024 * 1024;

/** Chữ của body, lấy về từng phần khi cần tới. */
export class BodyText {
  private readonly known: (string | Promise<string>)[] = [];
  /** Hai chữ khác nhau không bao giờ trùng tên này. */
  readonly key: string;
  readonly parts: number;
  /** Số ký tự, tính theo `length` của JavaScript. */
  readonly length: number;
  private readonly read: (index: number) => Promise<string>;

  constructor(
    key: string,
    parts: number,
    length: number,
    read: (index: number) => Promise<string>,
  ) {
    this.key = key;
    this.parts = parts;
    this.length = length;
    this.read = read;
  }

  static ofView(key: string, view: ViewOf, { parts, length }: ViewInfo): BodyText {
    return new BodyText(key, parts, length, (index) => call('response.part', { view, index }));
  }

  static of(key: string, text: string): BodyText {
    const parts: string[] = [];
    for (let at = 0; at < text.length; ) {
      let end = Math.min(at + PART, text.length);
      // Không tách `\r\n` hay hai nửa của một emoji.
      if (end < text.length && /[\r\ud800-\udbff]/.test(text.charAt(end - 1))) end++;
      parts.push(text.slice(at, end));
      at = end;
    }
    const made = new BodyText(key, parts.length, text.length, () => Promise.resolve(''));
    made.known.push(...parts);
    return made;
  }

  part(index: number): string | Promise<string> {
    const known = this.known[index];
    if (known !== undefined) return known;
    const work = this.read(index).then(
      (text) => {
        this.known[index] = text;
        return text;
      },
      (error) => {
        // Lần sau còn thử lại được.
        delete this.known[index];
        throw error;
      },
    );
    this.known[index] = work;
    return work;
  }

  async first(count: number): Promise<string[]> {
    const parts: string[] = [];
    for (let index = 0; index < Math.min(count, this.parts); index++) {
      parts.push(await this.part(index));
    }
    return parts;
  }

  async whole(): Promise<string> {
    return (await this.first(this.parts)).join('');
  }
}
