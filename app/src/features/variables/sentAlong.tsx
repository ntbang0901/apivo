import { askInTurn } from '@/features/parts/askInTurn';
import { t } from '@/i18n';
import { Questions, remember } from './questions';

// A request sent along (token, sign-in) with a question makes the engine stop and ask when needed.
askInTurn('questions', ({ run, about }, reply) => {
  if (about.type !== 'questions') return null;
  const { request, questions } = about;
  return (
    <Questions
      questions={questions}
      title={t('Fill in for “{name}”', { name: request })}
      description={t('This request is sent too because another one needs its response.')}
      submitLabel={t('Send')}
      // While running a whole collection it can be reopened from the results pane, so it may be set aside.
      later={run === null ? undefined : () => reply('later')}
      close={(answers) => {
        if (answers) remember(questions, answers);
        reply(answers ? { filled: answers } : 'deny');
      }}
    />
  );
});
