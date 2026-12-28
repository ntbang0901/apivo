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
            "Some characters can't be read as {charset}. Choose another encoding with the button next to the content type.",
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
              {t('Go there')}
            </Button>
          }
        >
          {t(
            "Couldn't format this, showing the raw text. Line {line}, column {column}: {message}",
            {
              line: problem.line,
              column: problem.column,
              message: problem.message,
            },
          )}
        </Banner>
      )}
      {isPlain && !problem && isText && (
        <Banner>{t('This body is too long to format, showing the raw text.')}</Banner>
      )}
    </>
  );
}
