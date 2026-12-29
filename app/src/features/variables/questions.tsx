import { type KeyboardEvent, useState } from 'react';
import type { Asked } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { type Answers, addGate, type Departure, setGatePrompt, type Warning } from '@/state/gates';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { confirm, openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import styles from './questions.module.css';

/** The previous answer, only in memory and per workspace. */
const remembered = new Map<string, string>();
const keyOf = (name: string) => `${currentWorkspace()} ${name}`;

const initial = ({ name, default: preset, options, masked }: Asked): string => {
  const last = masked ? undefined : remembered.get(keyOf(name));
  const isStillThere = last !== undefined && (!options.length || options.includes(last));
  return (isStillThere ? last : preset) ?? options[0] ?? '';
};

export function remember(questions: Asked[], answers: Answers): void {
  for (const { name, masked } of questions) {
    if (!masked) remembered.set(keyOf(name), answers[name] ?? '');
  }
}

/** A question mark in `{{?OTP code}}` is a question that must be answered before going. */
addGate('questions', async (departure) => {
  // If the questions cannot be read just go: the send or run will say what is missing.
  const asked =
    'send' in departure ? call('request.questions', departure.send) : askedByRun(departure);
  const questions = await asked.catch(() => null);
  return questions?.length ? { questions } : null;
});

const askedByRun = ({ run }: Extract<Departure, { run: unknown }>) => call('run.questions', run);

/** Asks every missing value and everything needing consent in one dialog. */
setGatePrompt(async (departure, questions, warnings) => {
  const [warning] = warnings;
  const message = warnings.map((one) => one.message).join(' ');
  const list = warnings.flatMap((one) => one.list ?? []);
  if (warning && !questions.length) {
    const { title, confirmLabel } = warning;
    const isAgreed = await confirm({
      title,
      message,
      details: list.length > 0 && <SentAlong list={list} />,
      confirmLabel,
      danger: true,
    });
    return isAgreed ? {} : null;
  }
  const words =
    'run' in departure
      ? { title: t('Fill in before running'), submit: t('Run') }
      : { title: t('Fill in before sending'), submit: t('Send') };
  const answers = await openDialog<Answers>((close) => (
    <Questions
      questions={questions}
      title={warning?.title ?? words.title}
      submitLabel={warning?.confirmLabel ?? words.submit}
      warning={warning && message}
      list={list}
      close={close}
    />
  ));
  if (!answers) return null;
  remember(questions, answers);
  return answers;
});

/** Enter goes, even on a select. A select's list opens with Space and arrows. */
function sendOnEnter(event: KeyboardEvent<HTMLElement>): void {
  const field = event.target as HTMLElement;
  if (event.key !== 'Enter' || field.getAttribute('aria-expanded') !== 'false') return;
  event.preventDefault();
  event.stopPropagation();
  field.closest('form')?.requestSubmit();
}

type Sent = NonNullable<Warning['list']>[number];

function SentAlong({ list }: { list: Sent[] }) {
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: a box that scrolls must be reachable by keyboard
    <ul className={styles.sent} tabIndex={0} aria-label={t('Requests also sent')}>
      {list.map(({ method, name }, index) => (
        <li key={index} title={name}>
          <span className={styles.method}>{method}</span>
          {name}
        </li>
      ))}
    </ul>
  );
}

interface Props {
  questions: Asked[];
  title: string;
  submitLabel: string;
  description?: string;
  /** Why to think hard before pressing the primary button. */
  warning?: Warning['message'] | undefined;
  list?: Sent[];
  /** Sets the question aside to look at something else, only where it can be reopened. */
  later?: (() => void) | undefined;
  close: (answers?: Answers) => void;
}

export function Questions(props: Props) {
  const { questions, title, description, submitLabel, warning, list = [], later, close } = props;
  const [answers, setAnswers] = useState<Answers>(() =>
    Object.fromEntries(questions.map((one) => [one.name, initial(one)])),
  );
  const put = (name: string) => (value: string) => setAnswers({ ...answers, [name]: value });
  return (
    <Dialog
      title={title}
      description={description}
      submitLabel={submitLabel}
      danger={Boolean(warning)}
      // While running a whole collection, clicking outside by accident must not count as refusing.
      steady={later !== undefined}
      extra={
        later && (
          <Button variant="ghost" onClick={later}>
            {t('Later')}
          </Button>
        )
      }
      onClose={() => close()}
      onDismiss={later}
      onSubmit={() => close(answers)}
    >
      <div className={styles.list} onKeyDownCapture={sendOnEnter}>
        {warning && (
          <Banner kind="warn">
            {warning}
            {list.length > 0 && <SentAlong list={list} />}
          </Banner>
        )}
        {questions.map(({ name, options, masked }, index) =>
          options.length ? (
            <Field key={name} id={`ask-${name}`} label={name}>
              <Select
                label={name}
                firstFocus={index === 0}
                value={answers[name] ?? ''}
                options={options.map((value) => ({ value, label: value }))}
                onChange={put(name)}
              />
            </Field>
          ) : (
            <TextField
              key={name}
              label={name}
              type={masked ? 'password' : 'text'}
              hint={masked ? t('Not remembered, and hidden in history.') : null}
              value={answers[name] ?? ''}
              onChange={put(name)}
              selectOnFocus
            />
          ),
        )}
      </div>
    </Dialog>
  );
}
