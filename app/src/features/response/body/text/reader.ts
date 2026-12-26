import { type Found, findAll, type Query } from './find';
import { type Outline, outlineOf } from './outline';

export type Question = { id: number } & (
  | { kind: 'text'; parts: string[] }
  | { kind: 'outline' }
  | { kind: 'find'; query: Query }
);
export type Answer = { id: number } & ({ result: Found | Outline | null } | { problem: string });

/** Phần chạy trong worker: giữ chữ và trả lời từng câu hỏi. */
export function createResponder(): (question: Question) => Answer {
  let text = '';
  return (question) => {
    const { id } = question;
    try {
      if (question.kind === 'find') return { id, result: findAll(text, question.query) };
      if (question.kind === 'outline') return { id, result: outlineOf(text) };
      // Khung chữ coi mọi kiểu xuống dòng là một ký tự, nên vị trí ở đây cũng phải tính như vậy.
      text = question.parts.join('').replace(/\r\n?/g, '\n');
      return { id, result: null };
    } catch (error) {
      return { id, problem: error instanceof Error ? error.message : String(error) };
    }
  };
}

/** Biểu thức chính quy viết dở có thể chạy gần như mãi mãi. */
const PATIENCE = 8000;

export class TooSlow extends Error {}

/** Đọc chữ ở một luồng khác, để tìm trong hàng chục MB mà gõ phím không trễ. */
export class Reader {
  private worker: Worker | null = null;
  private readonly waiting = new Map<number, (answer: Answer) => void>();
  private next = 0;
  private readonly parts: string[];

  constructor(parts: string[]) {
    this.parts = parts;
  }

  find(query: Query): Promise<Found> {
    return this.ask({ kind: 'find', query }) as Promise<Found>;
  }

  outline(): Promise<Outline> {
    return this.ask({ kind: 'outline' }) as Promise<Outline>;
  }

  close(): void {
    this.worker?.terminate();
    this.worker = null;
    this.waiting.clear();
  }

  private start(): Worker {
    const worker = new Worker(new URL('./reader.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }: MessageEvent<Answer>) => {
      this.waiting.get(data.id)?.(data);
      this.waiting.delete(data.id);
    };
    worker.postMessage({ id: this.next++, kind: 'text', parts: this.parts } satisfies Question);
    return worker;
  }

  private ask(question: { kind: 'outline' } | { kind: 'find'; query: Query }): Promise<unknown> {
    this.worker ??= this.start();
    const { worker } = this;
    const id = this.next++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.close();
        reject(new TooSlow());
      }, PATIENCE);
      this.waiting.set(id, (answer) => {
        clearTimeout(timer);
        if ('problem' in answer) reject(new Error(answer.problem));
        else resolve(answer.result);
      });
      worker.postMessage({ ...question, id } satisfies Question);
    });
  }
}
