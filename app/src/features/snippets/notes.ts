import type { Gap, SnippetNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { authName } from '../parts/authKinds';

const GAPS: Record<Gap, () => string> = {
  redirects: () => t('Thư viện này không tự đi theo chuyển hướng.'),
  alwaysRedirects: () => t('Thư viện này luôn tự đi theo chuyển hướng.'),
  timeout: () => t('Thư viện này không đặt được giới hạn thời gian.'),
  insecure: () => t('Thư viện này không bỏ qua được bước kiểm chứng chỉ TLS.'),
  http2: () => t('Thư viện này không chọn được HTTP/2.'),
  pickFile: () =>
    t('Trình duyệt chỉ đọc được file người dùng chọn, nên trang phải có ô chọn file.'),
  formFiles: () => t('Lệnh này không gửi được file trong form, nên mã thiếu các file đó.'),
  partDetails: () => t('Không đặt được tên file hoặc kiểu nội dung riêng cho từng phần của form.'),
  textPartType: () => t('Không đặt được kiểu nội dung cho phần chữ của form.'),
  method: () => t('Thư viện này không nhận method tự đặt.'),
  headerLetters: () => t('Thư viện này báo lỗi khi header có chữ có dấu.'),
  emptyHeader: () => t('Thư viện này bỏ mất header không có giá trị.'),
  browserHeader: () =>
    t('Trình duyệt không cho trang web tự đặt vài header của request này, như Cookie hay Host.'),
  bodyOfGet: () => t('Thư viện này bỏ body của GET và HEAD.'),
};

const loginName = (type: string) => authName({ type });
const places = (names: string[]) => names.map((name) => `{{${name}}}`).join(', ');
const quoted = (names: string[]) => names.map((name) => `"${name}"`).join(', ');

/** Lời giải thích của mỗi ghi chú, xếp theo việc người dùng cần làm. */
export function explain(notes: SnippetNote[]) {
  /** Phải sửa thì code mới chạy đúng. */
  const wrong: string[] = [];
  /** Bị che, hiện ra được. */
  const hidden: string[] = [];
  const others: string[] = [];
  for (const note of notes) {
    switch (note.kind) {
      case 'problem':
        wrong.push(sentence(note.text));
        break;
      case 'missing':
        wrong.push(t('Chưa có giá trị cho {names}.', { names: places(note.names) }));
        break;
      case 'secrets':
        hidden.push(t('Biến bí mật còn để tên: {names}.', { names: places(note.names) }));
        break;
      case 'masked':
        hidden.push(t('Giá trị nhạy cảm gõ thẳng trong request đã đổi thành ****.'));
        break;
      case 'loginMasked':
        hidden.push(
          t('Phần xác thực {login} được tính từ bí mật nên đã đổi thành ****.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginUnfilled':
        wrong.push(
          t('Phần xác thực {login} còn là **** vì phải có đủ giá trị mới tính được.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginUnsupported':
        wrong.push(
          t('Thư viện này không làm được xác thực {login}, nên mã chưa có phần đó.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginFetched':
        if (note.login === 'awsv4') {
          wrong.push(
            t(
              'Khóa AWS lấy từ profile trên máy này nên mã ghi ****. Hãy dùng SDK của AWS, hoặc ký bằng khóa của người chạy mã.',
            ),
          );
          break;
        }
        wrong.push(
          t('Token của {login} chưa có nên mã ghi ****. Lấy token rồi sinh lại mã.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginExpires':
        others.push(
          t('Chữ ký {login} vừa tính lúc này, có thể hết hạn sau ít phút.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'scripts':
        others.push(t('Script chạy trước khi gửi không có trong mã.'));
        break;
      case 'cookies':
        others.push(
          t('Khi gửi, app tự kèm cookie đã lưu: {names}. Mã không có các cookie này.', {
            names: note.names.join(', '),
          }),
        );
        break;
      case 'embedded':
        wrong.push(
          t(
            '{names} nằm ngay trong request nên chưa có trên máy. Lưu ra máy bằng nút cạnh tên file ở tab Body rồi hãy chạy mã.',
            { names: note.names.join(', ') },
          ),
        );
        break;
      case 'unchosen':
        wrong.push(
          note.names.length
            ? t('Ô {names} chưa chọn file, nên mã ghi tạm /path/to/file.', {
                names: quoted(note.names),
              })
            : t('Body chưa chọn file, nên mã ghi tạm /path/to/file.'),
        );
        break;
      case 'files':
        others.push(
          t('Đường dẫn file trong mã tính từ thư mục {folder}, nên hãy chạy mã ở đó.', {
            folder: note.folder,
          }),
        );
        break;
      case 'gap':
        others.push(GAPS[note.gap]());
        break;
    }
  }
  return { wrong, hidden, others };
}
