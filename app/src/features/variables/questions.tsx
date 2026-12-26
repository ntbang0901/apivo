import { type KeyboardEvent, useState } from 'react';
import type { Asked } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { addGate } from '@/state/gates';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import styles from './questions.module.css';

type Answers = Record<string, string>;

/** Câu trả lời lần trước, chỉ trong bộ nhớ và riêng từng workspace. */
const remembered = new Map<string, string>();
const keyOf = (name: string) => `${currentWorkspace()} ${name}`;

const initial = ({ name, default: preset, options, masked }: Asked): string => {
  const last = masked ? undefined : remembered.get(keyOf(name));
  const isStillThere = last !== undefined && (!options.length || options.includes(last));
  return (isStillThere ? last : preset) ?? options[0] ?? '';
};

/** Hỏi mọi giá trị còn thiếu trong một lần. `null` khi người dùng đổi ý. */
async function askFor(questions: Asked[]): Promise<Answers | null> {
  const answers = await openDialog<Answers>((close) => (
    <Questions questions={questions} close={close} />
  ));
  if (!answers) return null;
  for (const { name, masked } of questions) {
    if (!masked) remembered.set(keyOf(name), answers[name] ?? '');
  }
  return answers;
}

/** Một dấu hỏi trong `{{?Mã OTP}}` là một câu phải trả lời trước khi gửi. */
addGate('questions', async (request, asking) => {
  // Không đọc được câu hỏi thì cứ gửi: lần gửi sẽ nói rõ thiếu gì.
  const asked = (await call('request.questions', request).catch(() => null)) ?? [];
  const missing = asked.filter(({ name }) => !(name in asking.answers));
  const answers = missing.length ? await askFor(missing) : {};
  if (!answers) return null;
  Object.assign(asking.answers, answers);
  return asked.length ? { ...request, answers: { ...asking.answers } } : request;
});

/** Enter là gửi, kể cả khi đang đứng ở ô chọn. Mở danh sách của ô chọn thì có phím cách và mũi tên. */
function sendOnEnter(event: KeyboardEvent<HTMLElement>): void {
  const field = event.target as HTMLElement;
  if (event.key !== 'Enter' || field.getAttribute('aria-expanded') !== 'false') return;
  event.preventDefault();
  event.stopPropagation();
  field.closest('form')?.requestSubmit();
}

interface Props {
  questions: Asked[];
  close: (answers?: Answers) => void;
}

function Questions({ questions, close }: Props) {
  const [answers, setAnswers] = useState<Answers>(() =>
    Object.fromEntries(questions.map((one) => [one.name, initial(one)])),
  );
  const put = (name: string) => (value: string) => setAnswers({ ...answers, [name]: value });
  return (
    <Dialog
      title={t('Điền trước khi gửi')}
      submitLabel={t('Gửi')}
      onClose={() => close()}
      onSubmit={() => close(answers)}
    >
      <div className={styles.list} onKeyDownCapture={sendOnEnter}>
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
              hint={masked ? t('Không nhớ lại, và bị che trong lịch sử.') : null}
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
