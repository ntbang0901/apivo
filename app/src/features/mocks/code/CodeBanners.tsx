import type { MockDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { fromEngine, t } from '@/i18n';
import { save } from '@/shell/saving';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { showCode, useRunningMock } from '../state';
import { placeIn } from './files';
import { mergeCode } from './MergeDialog';
import { useSync } from './useSync';

/** The code is broken, or the source changed while the code was edited by hand. */
export function CodeBanners({ id, doc }: { id: string; doc: MockDoc }) {
  const problem = useRunningMock(id)?.problem;
  const { found, choose } = useSync(id, doc);
  const place = problem?.at ? placeIn(problem.at) : null;
  const compare = async () => {
    // With unsaved edits, save first, so the comparison is with the version on disk.
    if ((await save(id)) === null) return;
    const files = await attempt(t("Couldn't compare with the source"), () =>
      call('mock.syncPreview', { mock: id }),
    );
    const chosen = files && (await mergeCode(files));
    if (chosen) await choose(chosen);
  };
  const fromCollection = doc.from?.kind === 'collection';
  return (
    <>
      {problem && (
        <Banner
          kind="error"
          actions={
            place && (
              <Button size="sm" onClick={() => showCode(id, place.file, place.line)}>
                {t('Go to line {line}', { line: String(place.line) })}
              </Button>
            )
          }
        >
          {problem.stale
            ? t('The new code is broken, so the mock still runs the previous version. {problem}', {
                problem: [fromEngine(problem.message), problem.at].filter(Boolean).join(' · '),
              })
            : t('The code is broken. {problem}', {
                problem: [fromEngine(problem.message), problem.at].filter(Boolean).join(' · '),
              })}
        </Banner>
      )}
      {found?.state === 'edited' && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button size="sm" onClick={() => void compare()}>
                {t('Review differences')}
              </Button>
              <Button size="sm" onClick={() => void choose({ type: 'keep' })}>
                {t('Keep my code')}
              </Button>
            </>
          }
        >
          {fromCollection
            ? t("The collection changed, but you edited the code so it wasn't overwritten.")
            : t("The source changed, but you edited the code so it wasn't overwritten.")}
        </Banner>
      )}
      {found?.state === 'failed' && (
        <Banner kind="warn">
          {t("Couldn't regenerate the code from its source: {problem}", {
            problem: fromEngine(found.message),
          })}
        </Banner>
      )}
    </>
  );
}
