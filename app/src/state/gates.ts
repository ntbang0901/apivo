import type { Api, Asked, Outgoing } from '@/engine/api';

export type Answers = Record<string, string>;

/** Những gì đã hỏi, để gửi lại nhiều request liền nhau không hỏi hai lần cùng một điều. */
export interface Asking {
  answers: Answers;
  isConfirmed: boolean;
}

export const newAsking = (): Asking => ({ answers: {}, isConfirmed: false });

/**
 * What is about to leave: an item being edited, or a whole run. `isMessage` is a message on an open
 * connection, as opposed to opening one.
 */
export type Departure =
  { send: Outgoing; isMessage?: boolean } | { run: Api['run.start']['params'] };

/** Điều người dùng phải đồng ý trước khi đi. */
export interface Warning {
  title: string;
  message: string;
  /** What the message ends by announcing, when there is too much of it for a sentence. */
  list?: { method: string; name: string }[] | undefined;
  confirmLabel: string;
}

/** Điều một cửa cần người dùng làm trước khi đi. */
export interface Demand {
  questions?: Asked[];
  warning?: Warning;
}

/** Việc phải xong trước khi đi, ví dụ hỏi mã OTP. `null` khi không cần gì. */
type Gate = (departure: Departure, asking: Asking) => Promise<Demand | null>;

/** Hỏi trong một hộp thoại mọi thứ các cửa cần. `null` khi người dùng đổi ý. */
type Prompt = (
  departure: Departure,
  questions: Asked[],
  warnings: Warning[],
) => Promise<Answers | null>;

const gates = new Map<string, Gate>();
// Chưa có hộp hỏi thì thà không đi còn hơn đi mà không hỏi.
let prompt: Prompt = async () => null;

/** Tính năng tự ghi việc của mình vào đây, vì phần gửi không biết tới tính năng nào. */
export const addGate = (id: string, gate: Gate): void => {
  gates.set(id, gate);
};

export const setGatePrompt = (next: Prompt): void => {
  prompt = next;
};

/**
 * `null` khi người dùng đổi ý. Còn lại là những gì phải gửi kèm: câu trả lời, khi `departure` có
 * câu hỏi.
 */
export async function passGates(
  departure: Departure,
  asking: Asking = newAsking(),
): Promise<{ answers?: Answers } | null> {
  const questions: Asked[] = [];
  const warnings: Warning[] = [];
  for (const gate of gates.values()) {
    const demand = await gate(departure, asking);
    questions.push(...(demand?.questions ?? []));
    if (demand?.warning) warnings.push(demand.warning);
  }
  const missing = questions.filter(({ name }) => !(name in asking.answers));
  if (missing.length || warnings.length) {
    const answers = await prompt(departure, missing, warnings);
    if (!answers) return null;
    Object.assign(asking.answers, answers);
    asking.isConfirmed ||= warnings.length > 0;
  }
  return questions.length ? { answers: { ...asking.answers } } : {};
}
