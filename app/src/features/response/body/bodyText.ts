import type { ViewInfo, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';

/** The engine sends this many characters at a time, and text built in the interface is chunked the same. */
const PART = 1024 * 1024;

/** The body text, fetched in parts when needed. */
export class BodyText {
  private readonly known: (string | Promise<string>)[] = [];
  /** Two different texts never share this name. */
  readonly key: string;
  readonly parts: number;
  /** The character count, by JavaScript's `length`. */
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
      // Does not split `\r
      // ` or the two halves of an emoji.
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
        // It can be tried again later.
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
