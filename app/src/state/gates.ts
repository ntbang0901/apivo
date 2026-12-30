import type { Api, Asked, Outgoing } from '@/engine/api';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { writeBeforeSending } from './later';

export type Answers = Record<string, string>;

/** What was already asked, so resending several requests in a row does not ask twice. */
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

/** What the user must agree to before going. */
export interface Warning {
  title: string;
  message: string;
  /** What the message ends by announcing, when there is too much of it for a sentence. */
  list?: { method: string; name: string }[] | undefined;
  confirmLabel: string;
}

/** What one gate needs the user to do before going. */
export interface Demand {
  questions?: Asked[];
  warning?: Warning;
}

/** Work that must finish before going, for example asking an OTP code. `null` when nothing is needed. */
type Gate = (departure: Departure, asking: Asking) => Promise<Demand | null>;

/** Asks everything the gates need in one dialog. `null` when the user changes their mind. */
type Prompt = (
  departure: Departure,
  questions: Asked[],
  warnings: Warning[],
) => Promise<Answers | null>;

const gates = new Map<string, Gate>();
// With no question dialog, better not to go than to go without asking.
let prompt: Prompt = async () => null;

/** Features register their part here, since sending knows no feature. */
export const addGate = (id: string, gate: Gate): void => {
  gates.set(id, gate);
};

export const setGatePrompt = (next: Prompt): void => {
  prompt = next;
};

/**
 * `null` when the user changes their mind. Otherwise what has to be sent along: the answers, when `departure`
 * had questions.
 */
export async function passGates(
  departure: Departure,
  asking: Asking = newAsking(),
): Promise<{ answers?: Answers } | null> {
  // Every way of sending comes through here, and what was just typed may still be on its way to disk.
  if (!(await writeBeforeSending())) {
    toast(t("Not sent: a value you changed couldn't be stored."), { kind: 'error' });
    return null;
  }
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
