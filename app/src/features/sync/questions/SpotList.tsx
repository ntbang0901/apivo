import clsx from 'clsx';
import { useId, useMemo } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { QuestionView, SpotView } from '@/engine/api';
import { t } from '@/i18n';
import { moveInRadios } from '@/ui/radios';
import styles from './questions.module.css';
import { areShort, SpotValue } from './SpotValue';
import { mySide, otherName, spotTitle, theirSide } from './words';

interface SpotProps {
  spot: SpotView;
  other: string;
  /** `null` when there is only one place: the button row at the bottom answers at once. */
  isOther: boolean | null;
  onPick: (isOther: boolean) => void;
}

function Long({ spot, titles }: { spot: SpotView; titles: [string, string] }) {
  const { current, other } = spot;
  const [mine, theirs] = titles;
  const left = useMemo(() => ({ title: mine, text: current?.text ?? '' }), [mine, current?.text]);
  const right = useMemo(() => ({ title: theirs, text: other?.text ?? '' }), [theirs, other?.text]);
  return (
    <div className={styles.long}>
      <CompareView
        bare
        untitled
        left={left}
        right={right}
        language={(current ?? other)?.syntax ?? 'text'}
      />
    </div>
  );
}

function SpotChoice({ spot, other, isOther, onPick }: SpotProps) {
  const id = useId();
  const title = spotTitle(spot);
  const isBrief = !areShort(spot.current, spot.other);
  const isCovered = JSON.stringify(spot.current) === JSON.stringify(spot.other);
  const sides = [
    { takes: false, whose: t('Current version'), side: spot.current, twin: spot.other },
    { takes: true, whose: other, side: spot.other, twin: spot.current },
  ];
  return (
    <section className={styles.spot} aria-labelledby={id}>
      <h3 id={id} className={styles.spotTitle} title={title}>
        {title}
      </h3>
      {isCovered && (
        <p className={styles.covered}>{t('These values differ, but both are hidden.')}</p>
      )}
      <div
        className={clsx(styles.pair, isBrief && styles.above)}
        {...(isOther !== null && {
          role: 'radiogroup',
          'aria-labelledby': id,
          onKeyDown: moveInRadios,
        })}
      >
        {sides.map(({ takes, whose, side, twin }) => {
          const content = (
            <>
              <span className={styles.whose}>{whose}</span>
              <SpotValue side={side} twin={twin} isBrief={isBrief} />
            </>
          );
          if (isOther === null) {
            return (
              <div key={whose} className={styles.card}>
                {content}
              </div>
            );
          }
          const isChosen = isOther === takes;
          return (
            // biome-ignore lint/a11y/useSemanticElements: the option holds long text, which a radio input cannot
            <button
              key={whose}
              type="button"
              role="radio"
              aria-checked={isChosen}
              tabIndex={isChosen ? 0 : -1}
              className={clsx(styles.card, styles.choice)}
              onClick={() => onPick(takes)}
            >
              <span className={styles.dot} aria-hidden />
              <span className={styles.content}>{content}</span>
            </button>
          );
        })}
      </div>
      {isBrief && <Long spot={spot} titles={[t('Current version'), other]} />}
    </section>
  );
}

interface Props {
  question: QuestionView;
  /** Keys of the places set to the other version. */
  picks: string[];
  onPick: (key: string, isOther: boolean) => void;
}

export function SpotList({ question, picks, onPick }: Props) {
  const { spots } = question;
  const canPick = spots.length > 1;
  return (
    <div className={styles.spots}>
      <div className={styles.heads}>
        <span title={mySide(question)}>{mySide(question)}</span>
        <span title={theirSide(question)}>{theirSide(question)}</span>
      </div>
      {spots.map((spot) => (
        <SpotChoice
          key={spot.key}
          spot={spot}
          other={otherName(question)}
          isOther={canPick ? picks.includes(spot.key) : null}
          onPick={(isOther) => onPick(spot.key, isOther)}
        />
      ))}
      {!spots.length && <p className={styles.same}>{t('Both versions are now the same.')}</p>}
    </div>
  );
}
