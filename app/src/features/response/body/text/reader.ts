import { type Part, roleParts } from '@/editor/json/roles';
import { type Found, findAll, MOST_FOUND, type Query } from './find';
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
  /** Đọc một lần rồi giữ: cùng một chữ thì tên trường, giá trị vẫn ở chỗ cũ. */
  let parts: Part[] | null = null;
  return (question) => {
    const { id } = question;
    try {
      if (question.kind === 'find') {
        const { role = 'all' } = question.query;
        if (role !== 'all') parts ??= roleParts(text);
        return { id, result: findAll(text, question.query, MOST_FOUND, parts ?? []) };
      }
      if (question.kind === 'outline') return { id, result: outlineOf(text) };
      // Khung chữ coi mọi kiểu xuống dòng là một ký tự, nên vị trí ở đây cũng phải tính như vậy.
      text = question.parts.join('').replace(/\r\n?/g, '\n');
      parts = null;
      return { id, result: null };
    } catch (error) {
      return { id, problem: error instanceof Error ? error.message : String(error) };
    }
  };
}

/** Biểu thức chính quy viết dở có thể chạy gần như mãi mãi. */
const PATIENCE = 8000;
/** Người dùng đã gõ tiếp thì lần tìm cũ chỉ được chạy thêm chừng này. */
const GRACE = 300;

export class TooSlow extends Error {}
/** Đã có lần tìm mới hơn. */
export class Superseded extends Error {}

interface Job {
  question: { kind: 'outline' } | { kind: 'find'; query: Query };
  resolve: (result: Answer) => void;
  reject: (error: Error) => void;
}

/** Đọc chữ ở một luồng khác, để tìm trong hàng chục MB mà gõ phím không trễ. */
export class Reader {
  private worker: Worker | null = null;
  private running: Job | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private waiting: Job[] = [];
  private next = 0;
  private readonly parts: string[];

  constructor(parts: string[]) {
    this.parts = parts;
  }

  find(query: Query): Promise<Found> {
    const isFind = ({ question }: Job) => question.kind === 'find';
    const old = this.waiting.filter(isFind);
    for (const job of old) job.reject(new Superseded());
    this.waiting = this.waiting.filter((job) => !isFind(job));
    // Gõ thêm chữ nữa thì không được gia hạn cho lần đang chạy.
    if (!old.length && this.running && isFind(this.running)) {
      this.stopAfter(GRACE, new Superseded());
    }
    return this.ask({ kind: 'find', query }) as Promise<Found>;
  }

  outline(): Promise<Outline> {
    return this.ask({ kind: 'outline' }) as Promise<Outline>;
  }

  close(): void {
    clearTimeout(this.timer);
    this.worker?.terminate();
    this.worker = null;
    this.running = null;
    this.waiting = [];
  }

  private start(): Worker {
    const worker = new Worker(new URL('./reader.worker.ts', import.meta.url), { type: 'module' });
    worker.postMessage({ id: this.next++, kind: 'text', parts: this.parts } satisfies Question);
    return worker;
  }

  private ask(question: Job['question']): Promise<unknown> {
    return new Promise<Answer>((resolve, reject) => {
      this.waiting.push({ question, resolve, reject });
      this.runNext();
    }).then((answer) => {
      if ('problem' in answer) throw new Error(answer.problem);
      return answer.result;
    });
  }

  private runNext(): void {
    const job = this.running ? undefined : this.waiting.shift();
    if (!job) return;
    this.running = job;
    this.worker ??= this.start();
    const id = this.next++;
    this.worker.onmessage = ({ data }: MessageEvent<Answer>) => {
      if (data.id !== id) return;
      clearTimeout(this.timer);
      this.running = null;
      job.resolve(data);
      this.runNext();
    };
    this.stopAfter(PATIENCE, new TooSlow());
    this.worker.postMessage({ ...job.question, id } satisfies Question);
  }

  /** Không có cách nào ngắt một biểu thức đang chạy ngoài việc bỏ cả worker. */
  private stopAfter(patience: number, reason: Error): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.worker?.terminate();
      this.worker = null;
      this.running?.reject(reason);
      this.running = null;
      this.runNext();
    }, patience);
  }
}
