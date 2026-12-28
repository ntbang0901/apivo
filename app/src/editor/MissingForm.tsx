import { type FormEvent, type Ref, useImperativeHandle, useState } from 'react';
import { t } from '@/i18n';
import { declareVariable } from '@/state/keepVariable';
import { GLOBALS, nameOf, nodeOf } from '@/state/tree';
import { setTrial } from '@/state/trials';
import type { Where } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import type { Keep } from './VariableCard';
import styles from './VariableCard.module.css';

interface Props {
  name: string;
  /** Giá trị đang gõ thử. `null` khi chưa thử. */
  trial: string | null;
  where: Where;
  editNow: boolean;
  /** Bấm Gửi ngay khi vừa gõ xong thì giá trị phải được dùng, không phải bấm "Dùng thử" trước. */
  typed: Ref<Keep>;
  onDone: () => void;
}

/** Biến chưa khai báo ở đâu: thử một giá trị ngay, hoặc khai báo nó ở một nơi. */
export function MissingForm({ name, trial, where, editNow, typed, onDone }: Props) {
  const [text, setText] = useState(trial ?? '');
  const [secret, setSecret] = useState(false);
  useImperativeHandle<Keep, Keep>(typed, () =>
    text && text !== trial ? () => setTrial(name, text) : null,
  );
  const scopes = [where.environment, where.collection, GLOBALS].filter((id) => id !== null);
  const add = async (scope: string) => {
    try {
      await declareVariable({ scope, name, value: text, secret });
      toast(t('{{{name}}} is set', { name }), { kind: 'ok', description: nameFor(scope) });
      onDone();
    } catch (error) {
      toastError(t("Couldn't set it"), error);
    }
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (!text) return;
    setTrial(name, text);
    onDone();
  };
  return (
    <>
      <form className={styles.form} onSubmit={submit}>
        <input
          data-first-focus={editNow || undefined}
          aria-label={t('Temporary value')}
          className={styles.value}
          type={secret ? 'password' : 'text'}
          value={text}
          placeholder={t('Value')}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => setText(event.target.value)}
        />
        <Button type="submit" size="sm" disabled={!text || text === trial}>
          {t('Try it')}
        </Button>
        {trial !== null && (
          <Button
            size="sm"
            onClick={() => {
              setTrial(name, null);
              onDone();
            }}
          >
            {t('Clear')}
          </Button>
        )}
      </form>
      <p className={styles.about}>
        {t('A temporary value stays in memory and is gone when the app closes.')}
      </p>
      {/* biome-ignore lint/a11y/useSemanticElements: fieldset kéo theo viền và khoảng cách riêng */}
      <div role="group" aria-label={t('Add to')} className={styles.places}>
        <span className={styles.about}>{t('Add to')}</span>
        {scopes.map((scope) => (
          <Button key={scope} size="sm" disabled={!text} onClick={() => void add(scope)}>
            {nameFor(scope)}
          </Button>
        ))}
        <Checkbox label={t('Keep secret')} checked={secret} onChange={setSecret} />
      </div>
      <p className={styles.about}>
        {secret
          ? t(
              'The value goes to the encrypted store on this machine. Workspace files only get the name.',
            )
          : t('Adding it stores the value on this machine only, not in a workspace file yet.')}
      </p>
    </>
  );
}

function nameFor(scope: string): string {
  const node = nodeOf(scope);
  return node ? nameOf(node) : t('Globals');
}
