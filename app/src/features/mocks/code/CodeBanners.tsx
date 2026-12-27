import type { MockDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { showCode, useRunningMock } from '../state';
import { placeIn } from './files';
import { mergeCode } from './MergeDialog';
import { useSync } from './useSync';

/** Code đang hỏng, và nguồn đã đổi mà code đã được sửa tay. */
export function CodeBanners({ id, doc }: { id: string; doc: MockDoc }) {
  const problem = useRunningMock(id)?.problem;
  const { found, choose } = useSync(id, doc);
  const place = problem?.at ? placeIn(problem.at) : null;
  const compare = async () => {
    // Đang sửa dở thì lưu trước, để bản so là bản trên đĩa.
    if ((await save(id)) === null) return;
    const files = await attempt(t('Chưa so được với nguồn'), () =>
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
                {t('Tới dòng {line}', { line: String(place.line) })}
              </Button>
            )
          }
        >
          {problem.stale
            ? t('Code mới bị lỗi nên mock vẫn chạy bản trước. {problem}', {
                problem: [problem.message, problem.at].filter(Boolean).join(' · '),
              })
            : t('Code bị lỗi. {problem}', {
                problem: [problem.message, problem.at].filter(Boolean).join(' · '),
              })}
        </Banner>
      )}
      {found?.state === 'edited' && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button size="sm" onClick={() => void compare()}>
                {t('Xem khác biệt')}
              </Button>
              <Button size="sm" onClick={() => void choose({ type: 'keep' })}>
                {t('Giữ code của tôi')}
              </Button>
            </>
          }
        >
          {fromCollection
            ? t('Collection đã đổi, mà code đã được bạn sửa nên chưa bị ghi đè.')
            : t('Nguồn đã đổi, mà code đã được bạn sửa nên chưa bị ghi đè.')}
        </Banner>
      )}
      {found?.state === 'failed' && (
        <Banner kind="warn">
          {t('Chưa sinh lại được code từ nguồn: {problem}', { problem: found.message })}
        </Banner>
      )}
    </>
  );
}
