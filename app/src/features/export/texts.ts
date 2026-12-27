import type { ExportPlan, OmissionNote, PlainSecret } from '@/engine/api';
import { variableNames } from '@/features/parts/leftBehind';
import { t } from '@/i18n';
import { nameOf } from '@/state/tree';

/** Đường đi tới phần tử. Biến toàn cục không có tên riêng nên gọi như mọi chỗ khác trong app. */
export const placeName = ({ item, name }: { item: string; name: string }) =>
  nameOf({ id: item, name });

export const secretCount = ({ secrets }: ExportPlan): number =>
  secrets.reduce((sum, { variables }) => sum + variables.length, 0);

/** Nhiều hơn thế thì không ai đọc hết, mà còn đẩy các phần khác khỏi màn hình. */
const NAMED = 12;

/** Tên các biến bí mật. Có từ hai nơi trở lên thì kèm tên nơi, vì môi trường nào cũng có `token`. */
export function secretNames(plan: ExportPlan): string {
  let left = NAMED;
  const shown = [];
  for (const place of plan.secrets) {
    const variables = place.variables.slice(0, left);
    left -= variables.length;
    if (variables.length) shown.push({ name: placeName(place), variables });
  }
  const names =
    plan.secrets.length > 1 ? variableNames(shown) : (shown[0]?.variables.join(', ') ?? '');
  const more = secretCount(plan) - (NAMED - left);
  return more > 0 ? t('{names} và {count} biến nữa', { names, count: more }) : names;
}

/** Vì sao một thứ không đi theo file, theo mã mà phần ruột đặt. */
export function noteText(note: OmissionNote): string {
  switch (note.code) {
    case 'itemNotWritten':
      return t('đây là {kind}, định dạng này không chứa được nên bị bỏ ra', { kind: note.kind });
    case 'broken':
      return t('file đang có lỗi nên không nằm trong file xuất: {path} ({why})', {
        path: note.path,
        why: note.why,
      });
    case 'inheritsFrom':
      return t(
        'lấy biến từ “{base}”: file đã gộp đủ biến, nhưng sau này sửa “{base}” thì không đổi theo',
        { base: note.base },
      );
    case 'environmentLook':
      return t('màu và đánh dấu môi trường thật không đi theo');
    case 'environmentDescription':
      return t('mô tả của môi trường không đi theo');
    case 'status':
      return t('trạng thái “{status}” không đi theo', { status: note.status });
    case 'savedRuns':
      return t('cách chạy đã lưu không đi theo: {names}', { names: note.names });
    case 'attachedEnvironments':
      return t('danh sách môi trường đi kèm không đi theo, sang app kia phải tự chọn môi trường');
    case 'sharedHeaders':
      return t(
        'header đặt chung ở đây được ghi thẳng vào từng request bên trong, vì Postman không có chỗ đặt chung',
      );
    case 'ownProxy':
      return t('proxy riêng không đi theo, sang app kia phải đặt lại');
    case 'headerPresets':
      return t('mẫu header không đi theo: {names}', { names: note.names });
    case 'tags':
      return t('nhãn không đi theo: {names}', { names: note.names });
    case 'unknownKeys':
      return t('khóa tự ghi trong file không đi theo: {names}', { names: note.names });
    case 'ownSyntax':
      return t('chỉ {app} hiểu {names}, app khác gửi đi nguyên chữ', { names: note.names });
    case 'vaultInText':
      return t(
        'Postman không đọc được két của {app}: {names} thành biến bí mật để trống, tên bắt đầu bằng “vault-”, hãy điền giá trị',
        { names: note.names },
      );
    case 'vaultPointers':
      return t('biến trỏ vào két của {app} được để trống, hãy điền giá trị: {names}', {
        names: note.names,
      });
    case 'link':
      return t('liên kết với request gốc không đi theo, file chứa bản đầy đủ');
    case 'linkOutside':
      return t('liên kết không đi theo vì request gốc không nằm trong file; file chứa bản đầy đủ');
    case 'savedBodies':
      return t('chỉ body đang chọn được xuất, {count} body đã lưu khác không đi theo', {
        count: note.count,
      });
    case 'baseline':
      return t('Postman không có mốc so sánh, ví dụ làm mốc thành ví dụ thường');
    case 'oldUrlRules':
      return t(
        'file Postman không ghi được cách mã hóa URL cũ, sang Postman request được gửi theo cách mới',
      );
    case 'attachment':
      return t('file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất', {
        path: note.path,
      });
    case 'authNotWritten':
      return t(
        'kiểu xác thực “{kind}” không viết được vào file .http, request được ghi không kèm nó',
        { kind: note.kind },
      );
    case 'awsNeedsVsCode':
      return t('chỉ REST Client của VS Code ký được xác thực AWS');
    case 'restClientSkipsEnvFiles':
      return t(
        'REST Client của VS Code không đọc http-client.env.json: muốn gửi bằng nó, chép biến ở đây vào cài đặt rest-client.environmentVariables',
      );
    case 'requestScripts':
      return t('script không chạy được trong file .http, chỉ được ghi thành chú thích');
    case 'sharedScripts':
      return t('script chung ở đây không đi theo vào file .http');
    case 'requestChecks':
      return t('bảng kiểm tra không chạy được trong file .http, chỉ được ghi thành chú thích');
    case 'sharedChecks':
      return t('bảng kiểm tra chung ở đây không đi theo vào file .http');
    case 'readerMayNotKnow':
      return t('trình đọc file .http có thể không hiểu {names}', { names: note.names });
    case 'examplesNotWritten':
      return t('ví dụ đã lưu không đi theo vào file .http');
    case 'bodyMarks':
      return t('body có dòng mở đầu bằng ###, “< ” hoặc “> ”, trình đọc file .http sẽ hiểu khác');
    case 'binaryPart':
      return t(
        'file “{name}” nằm sẵn trong request không viết được vào file .http, hãy đặt file đó cạnh file .http',
        { name: note.name },
      );
    case 'loginOutside':
      return t(
        'request đăng nhập mà xác thực ở đây dùng không nằm trong file, nhập vào workspace khác thì phải chọn lại',
      );
    case 'environmentsOutside':
      return t(
        'môi trường mà collection này nhắc tới không nằm trong file, nhập vào workspace khác thì phải chọn lại',
      );
    case 'protoFiles':
      return t('file định nghĩa gRPC không nằm trong file xuất, chép riêng: {names}', {
        names: note.names,
      });
    case 'postmanAuth':
      return authText(note.kind);
  }
}

function authText(kind: string): string {
  if (kind === 'loginRequest') {
    return t(
      'Postman không có kiểu lấy token từ request đăng nhập. Hãy thay bằng script chạy trước request, hoặc một kiểu OAuth 2.0. File ghi là không xác thực',
    );
  }
  if (kind === 'awsv4') {
    return t('Postman không đọc được khóa từ profile AWS trên máy. Hãy điền khóa vào biến');
  }
  return t('Postman không có cách lấy token bằng mã thiết bị. Hãy chọn cách lấy khác');
}

/** Loại ô có mật khẩu viết thẳng, ví dụ `header Authorization`. */
export function plainLabel({ part, field }: PlainSecret): string {
  switch (part) {
    case 'header':
      return t('header {field}', { field });
    case 'param':
      return t('tham số {field}', { field });
    case 'auth':
      return t('xác thực: {field}', { field });
    case 'url':
      return t('địa chỉ');
    case 'body':
      return field ? t('body đã lưu “{field}”', { field }) : t('body');
    case 'formField':
      return field ? t('ô của form {field}', { field }) : t('ô của form');
    case 'scriptBefore':
      return t('script chạy trước');
    case 'scriptAfter':
      return t('script chạy sau');
    case 'check':
      return field ? t('dòng kiểm tra {field}', { field }) : t('dòng kiểm tra');
    case 'example':
      return t('ví dụ “{field}”', { field });
    case 'variable':
      return t('biến {field}', { field });
    case 'message':
      return field ? t('tin “{field}”', { field }) : t('tin đang soạn');
    case 'proxy':
      return t('proxy riêng');
    case 'text':
      return t('tên, mô tả hoặc chữ khác');
  }
}
