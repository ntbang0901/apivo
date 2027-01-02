import clsx from 'clsx';
import { useState } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { SpecChange } from '@/engine/api';
import { call } from '@/engine/client';
import { AskAi } from '@/features/parts/AskAi';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';
import { Checkbox, Segmented } from '@/ui/Toggle';
import { answerOf, type Choices, keyOf } from './choices';
import styles from './specification.module.css';
import { reasonOf, sentenceOf, summary } from './words';

interface Props {
  comparison: string;
  change: SpecChange;
  choices: Choices;
  onTake: (change: SpecChange, isTaken: boolean) => void;
  onLeaveOut: (change: SpecChange, isLeftOut: boolean) => void;
  onMatch: (at: string, request: string) => void;
  onClose: () => void;
  onAsk: (change: SpecChange) => void;
}

export function ChangeDetail(props: Props) {
  const { comparison, change, choices, onTake } = props;
  const isLeftOut = choices.leftOut.has(keyOf(change));
  const answer = answerOf(change, choices);
  return (
    <section className={styles.detail} aria-label={namedOr(change.name)}>
      <h3 className={styles.heading}>
        <MethodLabel method={change.method} /> <LongText text={namedOr(change.name)} />
      </h3>
      <p className={styles.reason}>
        {change.kind === 'update' && `${sentenceOf(change)}. `}
        {reasonOf(change)}
      </p>
      {change.kind === 'decision' && (
        <>
          <Values change={change} />
          <Segmented
            label={t('Which side to keep')}
            value={answer}
            options={[
              { value: 'mine', label: t('Keep mine') },
              { value: 'theirs', label: t('Use the specification') },
            ]}
            onChange={(side) => onTake(change, side === 'theirs')}
          />
          <Outcome answer={answer} />
        </>
      )}
      {change.kind === 'match' && <Candidates key={change.at} {...props} />}
      <div className={styles.buttons}>
        {change.kind === 'decision' && (
          <AskAi
            tooltip={t('Ask an agent to explain both values')}
            onAsk={() => props.onAsk(change)}
          />
        )}
        {change.id && (
          <Button
            size="sm"
            onClick={() => {
              openItem(change.id);
              props.onClose();
            }}
          >
            {t('Open the request')}
          </Button>
        )}
        {change.kind === 'new' && (
          <Checkbox
            label={t("Don't offer it again")}
            checked={isLeftOut}
            onChange={(isChecked) => props.onLeaveOut(change, isChecked)}
          />
        )}
      </div>
      {change.kind !== 'gone' && <Preview comparison={comparison} n={change.n} />}
    </section>
  );
}

/** All three are laid out and one is seen, so choosing does not move what is below. */
function Outcome({ answer }: { answer: 'mine' | 'theirs' | '' }) {
  const outcomes = {
    '': t('Your version stays, and this is asked again, until you choose.'),
    mine: t('Your version stays. This is asked again only if the specification changes it again.'),
    theirs: t('The specification replaces your version when you apply.'),
  };
  return (
    <div className={clsx(styles.outcomes, styles.reason)}>
      {Object.entries(outcomes).map(([of, words]) => (
        <p key={of} data-off={of !== answer || undefined}>
          {words}
        </p>
      ))}
    </div>
  );
}

function Values({ change }: { change: SpecChange }) {
  const part = change.parts[0];
  if (!part) return null;
  const name = part.name ? `${summary([part])}: ${part.name}` : summary([part]);
  return (
    <dl className={styles.values} aria-label={name}>
      <dt>{t('Yours')}</dt>
      <dd>{part.mine === null ? t('Not there') : <LongText text={part.mine} />}</dd>
      <dt>{t('Specification')}</dt>
      <dd>{part.theirs === null ? t('Not there') : <LongText text={part.theirs} />}</dd>
    </dl>
  );
}

function Candidates({ change, onMatch }: Props) {
  const [picked, setPicked] = useState(change.candidates[0]?.id ?? '');
  return (
    <fieldset className={styles.candidates}>
      <legend>{t('Which request is this operation?')}</legend>
      {change.candidates.map((one) => (
        <label key={one.id}>
          <input
            type="radio"
            name="candidate"
            checked={picked === one.id}
            onChange={() => setPicked(one.id)}
          />
          <span>{namedOr(one.name)}</span>
          <span className={styles.url}>{one.url}</span>
        </label>
      ))}
      <Button size="sm" onClick={() => onMatch(change.at, picked)}>
        {t('Use this request')}
      </Button>
    </fieldset>
  );
}

function Preview({ comparison, n }: { comparison: string; n: number }) {
  const { value, problem } = useRefreshed(`${comparison} ${n}`, () =>
    call('spec.preview', { comparison, change: n }),
  );
  if (problem) return <Banner kind="error">{sentence(problem)}</Banner>;
  if (!value) return null;
  return (
    <div className={styles.compare}>
      <CompareView
        // A request that is all new has nothing to stand beside.
        layout={value.before ? 'columns' : 'lines'}
        left={{ title: t('Yours'), text: value.before }}
        right={{ title: t('After this change'), text: value.after }}
      />
    </div>
  );
}
