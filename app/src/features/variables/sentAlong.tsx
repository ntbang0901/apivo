import { askInTurn } from '@/features/parts/askInTurn';
import { t } from '@/i18n';
import { Questions, remember } from './questions';

// Request được gửi kèm (lấy token, đăng nhập) mà có câu hỏi thì phần ruột dừng lại hỏi ngay lúc cần.
askInTurn('questions', ({ run, about }, reply) => {
  if (about.type !== 'questions') return null;
  const { request, questions } = about;
  return (
    <Questions
      questions={questions}
      title={t('Fill in for “{name}”', { name: request })}
      description={t('This request is sent too because another one needs its response.')}
      submitLabel={t('Send')}
      // Đang chạy cả collection thì còn mở lại được từ khung kết quả, nên cho cất đi xem cái khác.
      later={run === null ? undefined : () => reply('later')}
      close={(answers) => {
        if (answers) remember(questions, answers);
        reply(answers ? { filled: answers } : 'deny');
      }}
    />
  );
});
