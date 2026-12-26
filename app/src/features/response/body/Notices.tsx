import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import type { Body } from './useBody';

interface Props {
  body: Body;
  isText: boolean;
  goTo: (line: number, column: number) => void;
}

/** Những điều cần biết trước khi tin vào phần chữ đang hiện. */
export function Notices({ body: { info, isPlain, wanted }, isText, goTo }: Props) {
  const { problem, charset, broken } = info;
  const isAsked = wanted.view.indent !== undefined;
  return (
    <>
      {broken && isText && (
        <Banner kind="warn">
          {t(
            'Có chỗ không đọc được theo bộ mã {charset}. Hãy chọn bộ mã khác ở nút cạnh tên loại nội dung.',
            {
              charset,
            },
          )}
        </Banner>
      )}
      {problem && info.parts === 0 && <Banner kind="warn">{problem.message}</Banner>}
      {problem && isAsked && info.parts > 0 && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => goTo(problem.line, problem.column)}>
              {t('Tới chỗ đó')}
            </Button>
          }
        >
          {t('Chưa làm đẹp được, đang hiện bản gốc. Dòng {line}, cột {column}: {message}', {
            line: problem.line,
            column: problem.column,
            message: problem.message,
          })}
        </Banner>
      )}
      {isPlain && !problem && isText && (
        <Banner>{t('Body này quá dài để làm đẹp, đang hiện bản gốc.')}</Banner>
      )}
    </>
  );
}
