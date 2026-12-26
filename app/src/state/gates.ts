import type { Outgoing } from '@/engine/api';

/** Những gì đã hỏi, để gửi lại nhiều request liền nhau không hỏi hai lần cùng một điều. */
export interface Asking {
  answers: Record<string, string>;
  isConfirmed: boolean;
}

export const newAsking = (): Asking => ({ answers: {}, isConfirmed: false });

/** Việc phải xong trước khi gửi hay nối, ví dụ hỏi mã OTP. Trả về `null` khi người dùng đổi ý. */
type Gate = (outgoing: Outgoing, asking: Asking) => Promise<Outgoing | null>;

const gates = new Map<string, Gate>();

/** Tính năng tự ghi việc của mình vào đây, vì phần gửi không biết tới tính năng nào. */
export const addGate = (id: string, gate: Gate): void => {
  gates.set(id, gate);
};

export async function passGates(
  outgoing: Outgoing,
  asking: Asking = newAsking(),
): Promise<Outgoing | null> {
  let next: Outgoing | null = outgoing;
  for (const gate of gates.values()) {
    if (next) next = await gate(next, asking);
  }
  return next;
}
