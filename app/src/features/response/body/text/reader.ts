import { type Part, roleParts } from '@/editor/json/roles';
import { type Found, findAll, MOST_FOUND, type Query } from './find';
import { type Outline, outlineOf } from './outline';

export type Question = { id: number } & (
  | { kind: 'text'; parts: string[] }
  | { kind: 'outline' }
  | { kind: 'find'; query: Query }
);
export type Answer = { id: number } & ({ result: Found | Outline | null } | { problem: string });

/** The text pane counts every line ending as one character, so positions here must too. */
const joined = (parts: string[]): string => parts.join('').replace(/\r\n?/g, '\n');

/** The part running in the worker: holds the text and answers each question. */
export function createResponder(): (question: Question) => Answer {
  let text = '';
  /** Read once and kept: in the same text field names and values stay where they are. */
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
      text = joined(question.parts);
      parts = null;
      return { id, result: null };
    } catch (error) {
      return { id, problem: error instanceof Error ? error.message : String(error) };
    }
  };
}

/** A half-written regular expression can run almost forever. */
const PATIENCE = 8000;
/** Once the user types on, the old search only gets this much longer. */
const GRACE = 300;
/**
 * Each worker is its own JavaScript machine with its own copy of the text, so it is dropped once it has
 * answered. While searching it waits this much longer, since users tend to keep typing.
 */
const REST = 5000;
/**
 * Text shorter than this gets its indentation outline computed in place, which is faster than starting a
 * worker.
 */
const SMALL = 1024 * 1024;

export class TooSlow extends Error {}
/** A newer search exists. */
export class Superseded extends Error {}

interface Job {
  question: { kind: 'outline' } | { kind: 'find'; query: Query };
  resolve: (result: Answer) => void;
  reject: (error: Error) => void;
}

/** Reads the text on another thread, so searching tens of MB does not delay typing. */
export class Reader {
  private worker: Worker | null = null;
  private running: Job | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private resting: ReturnType<typeof setTimeout> | undefined;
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
    // Typing more does not extend the running one.
    if (!old.length && this.running && isFind(this.running)) {
      this.stopAfter(GRACE, new Superseded());
    }
    return this.ask({ kind: 'find', query }) as Promise<Found>;
  }

  outline(): Promise<Outline> {
    const length = this.parts.reduce((sum, part) => sum + part.length, 0);
    if (length <= SMALL) return Promise.resolve(outlineOf(joined(this.parts)));
    return this.ask({ kind: 'outline' }) as Promise<Outline>;
  }

  close(): void {
    clearTimeout(this.timer);
    this.drop();
    this.running = null;
    this.waiting = [];
  }

  private drop(): void {
    clearTimeout(this.resting);
    this.worker?.terminate();
    this.worker = null;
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

  private rest(wait: number): void {
    clearTimeout(this.resting);
    this.resting = setTimeout(() => this.drop(), wait);
  }

  private runNext(): void {
    const job = this.running ? undefined : this.waiting.shift();
    if (!job) return;
    clearTimeout(this.resting);
    this.running = job;
    this.worker ??= this.start();
    const id = this.next++;
    this.worker.onmessage = ({ data }: MessageEvent<Answer>) => {
      if (data.id !== id) return;
      clearTimeout(this.timer);
      this.running = null;
      job.resolve(data);
      this.rest(job.question.kind === 'find' ? REST : 0);
      this.runNext();
    };
    this.stopAfter(PATIENCE, new TooSlow());
    this.worker.postMessage({ ...job.question, id } satisfies Question);
  }

  /** The only way to stop a running expression is to drop the whole worker. */
  private stopAfter(patience: number, reason: Error): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.drop();
      this.running?.reject(reason);
      this.running = null;
      this.runNext();
    }, patience);
  }
}
