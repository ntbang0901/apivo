import type { Dictionary } from '@/i18n';

export const setupVietnamese: Dictionary = {
  Iterations: 'Iterations',
  'Data file': 'File dữ liệu',
  'Run configuration': 'Run configuration',
  'Iterations at the same time': 'Số iteration chạy cùng lúc',
  'Runs these same requests from the command line, straight from the workspace files.':
    'Chạy cùng những request này từ dòng lệnh, đọc thẳng file của workspace.',
  'Also write a JUnit report': 'Ghi thêm báo cáo JUnit',
  'Run it in the workspace folder: {folder}': 'Chạy trong folder workspace: {folder}',
  'Set these environment variables on the machine first: {names}. Secret values are not in the files.':
    'Đặt variable environment trên máy chạy trước: {names}. Giá trị bí mật không có trong file.',
  "The command uses the values in the files. It can't see this machine's own values of: {names}.":
    'Dòng lệnh dùng giá trị trong file, không thấy giá trị riêng trên máy này của: {names}.',
  'Requests run side by side within an iteration only when the run configuration is saved under a name.':
    'Phần chạy cùng lúc trong một iteration chỉ có tác dụng khi run configuration đã lưu và có tên.',
  "There is one command per collection, so variables don't carry over from one to the next.":
    'Mỗi collection một lệnh, nên variable không truyền từ collection trước sang sau.',
  "Cookies in the app don't come along. The command starts with an empty cookie jar.":
    'Cookie đang có trong app không theo sang, lệnh bắt đầu với kho cookie trống.',
  "The app's proxy doesn't come along. Add --proxy if the machine needs one.":
    'Proxy đặt trong app không theo sang. Thêm --proxy nếu máy chạy cần.',
  "The app's client certificates don't come along. Add --ssl-client-cert if needed.":
    'Certificate client đặt trong app không theo sang. Thêm --ssl-client-cert nếu cần.',
  "The data file is outside the workspace, so other machines won't have it.":
    'File dữ liệu nằm ngoài workspace, nên máy khác sẽ không có file đó.',
  "Can't use this file": 'Không dùng được file này',
  'Choose a data file': 'Chọn file dữ liệu',
  'Read the file again': 'Đọc lại file',
  'Remove the data file': 'Bỏ file dữ liệu',
  'Choose a CSV or JSON file…': 'Chọn file CSV hoặc JSON…',
  'Runs {count} {count:iteration|iterations}, one per row.':
    'Chạy {count} iteration, mỗi iteration một dòng.',
  'Uses only the first {count} of {total} rows.': 'Chỉ dùng {count} dòng đầu trong {total} dòng.',
  'The data has {total} {total:row|rows}, then starts over from the first one.':
    'Dữ liệu có {total} dòng, hết thì quay lại dòng đầu.',
  'The data has {total} {total:row|rows}, later iterations reuse the last one.':
    'Dữ liệu có {total} dòng, các iteration sau đó dùng lại dòng cuối.',
  'Data for each iteration': 'Dữ liệu cho từng iteration',
  'CSV or JSON file': 'File CSV hoặc JSON',
  'More iterations than rows': 'Iteration nhiều hơn số dòng',
  'Reuse the last row': 'Dùng lại dòng cuối',
  'Back to the first row': 'Quay lại dòng đầu',
  'Stop when rows run out': 'Dừng khi hết dòng',
  '{rows} {rows:row|rows}, {columns} {columns:column|columns}': '{rows} dòng, {columns} cột',
  "{count} {count:line has|lines have} a different number of cells than the header, starting with line {first}. Extra cells are dropped, and missing cells don't become variables.":
    '{count} dòng có số ô khác số cột, đầu tiên là dòng {first}. Ô thừa bị bỏ, ô thiếu thì không có variable.',
  'Show the whole table': 'Xem cả bảng',
  '{path}, first {count} of {total} rows': '{path}, {count} dòng đầu trong {total} dòng',
  'Rows of the file': 'Các dòng của file',
  Iteration: 'Iteration',
  'When a request fails': 'Khi có request hỏng',
  Then: 'Lúc đó thì',
  'Keep going to the end': 'Chạy tiếp tới hết',
  "Stop when it can't be sent": 'Dừng khi không gửi được',
  'Or when a script breaks. Failed tests do not stop the run.':
    'Hoặc khi script lỗi. Test hỏng thì vẫn chạy tiếp.',
  'Stop at the first failure': 'Dừng ở chỗ hỏng đầu tiên',
  times: 'lần',
  'Wait between': 'Cách nhau',
  'Sends again until every test passes, useful when waiting for a background job.':
    'Gửi lại tới khi mọi test đạt, để chờ một việc chạy nền xong.',
  'Status 400 and up also counts as failed': 'Status từ 400 trở lên cũng là hỏng',
  Pace: 'Nhịp chạy',
  'Delay between requests': 'Nghỉ giữa hai request',
  'Time limit for the run': 'Tối đa cho cả run',
  'No limit': 'Không giới hạn',
  "Each iteration has its own copy of the variables and can't see changes from others.":
    'Mỗi iteration dùng một bản variable riêng, không thấy iteration khác sửa gì.',
  'Tags of requests that run side by side': 'Nhãn của request chạy cùng lúc trong một vòng',
  'Cookies and variables': 'Cookie và variable',
  'Share with other requests': 'Dùng chung với các request khác',
  'Start with an empty jar': 'Bắt đầu với kho trống',
  'Parallel iterations share cookies': 'Các iteration chạy cùng lúc dùng chung cookie',
  'Keep variable changes made by scripts': 'Giữ những gì script đổi trong variable',
  'What to keep': 'Giữ kết quả',
  'Keep all': 'Giữ tất cả',
  'Only for failed requests': 'Chỉ giữ của request hỏng',
  "Don't keep": 'Không giữ',
  'Lightest, for very large runs.': 'Nhẹ nhất, dành cho run rất lớn.',
  'No environment': 'Không dùng environment',
  'Active: {name}': 'Đang bật: {name}',
  'Same as the app, none active now': 'Theo app, đang chưa bật cái nào',
  "Follows the app's active environment.": 'Đổi environment của app thì run sau đổi theo.',
  'Run only this': 'Chỉ chạy mục này',
  'Move to top': 'Đưa lên đầu',
  'Move to bottom': 'Đưa xuống cuối',
  'Run side by side with its neighbors': 'Chạy cùng lúc với mục đứng cạnh',
  'Requests to run': 'Request sẽ chạy',
  '{count}/{total} {total:request|requests}': '{count}/{total} request',
  "Skipping {count} {name} {count:item|items}: collection runs can't run them yet.":
    'Bỏ qua {count} mục {name}, chưa chạy được cả bộ.',
  'Back to tree order': 'Về thứ tự trong cây',
  'No request has the chosen tags': 'Không request nào mang nhãn đã chọn',
  'Remove some tags in the Tags menu above.': 'Bỏ bớt nhãn trong ô Nhãn ở trên.',
  'Add requests to the collection, then come back.':
    'Thêm request vào collection rồi quay lại đây.',
  'Nothing here can be run yet': 'Chưa có gì chạy được ở đây',
  'Collection runs only handle HTTP requests for now. Open other kinds and call them one by one.':
    'Chạy cả bộ mới chạy được request HTTP. Loại khác thì mở ra rồi gọi từng cái.',
  'side by side': 'cùng lúc',
  'No tags yet': 'Chưa có nhãn nào',
  'Add tags to folders under Overview and to requests under Docs.':
    'Thêm nhãn cho folder ở mục Tổng quan, cho request ở mục Tài liệu.',
  'Run only tags': 'Chỉ chạy nhãn',
  'Clear tag filter': 'Bỏ lọc theo nhãn',
  "Couldn't save the run configuration": 'Chưa lưu được run configuration',
  'Save run configuration': 'Lưu run configuration',
  'Example: Smoke test': 'Ví dụ: Smoke test',
  'This name is taken': 'Tên này đã có rồi',
  'Saved “{name}” in the collection': 'Đã lưu “{name}” vào collection',
  'The command line runs it with --run "{name}".': 'Dòng lệnh chạy được bằng --run "{name}".',
  'Rename run configuration': 'Đổi tên run configuration',
  'Deleted “{name}”': 'Đã xóa “{name}”',
  'Saved configurations': 'Configuration đã lưu',
  'Save changes to “{name}”': 'Lưu thay đổi vào “{name}”',
  'Save as new…': 'Lưu thành configuration mới…',
  'Back to defaults': 'Về mặc định',
  'Delete “{name}”': 'Xóa “{name}”',
  edited: 'đã sửa',
  'Collection runs use what is saved in the files.':
    'Chạy collection dùng nội dung đã lưu trong file.',
  "Couldn't start the run": 'Chưa chạy được',
  "Couldn't stop the run": 'Chưa dừng được',
  'With iterations running at the same time, only the last finished iteration keeps its variables, and pressing Stop keeps nothing from the collection still running.':
    'Nhiều iteration cùng lúc thì chỉ giữ variable của iteration cuối đã xong, và bấm Dừng giữa chừng thì không giữ gì của collection đang chạy.',
  'Set the answers in environment variables on the machine first: {names}. The answers are not part of the command.':
    'Đặt câu trả lời vào variable environment trên máy chạy trước: {names}. Câu trả lời không nằm trong lệnh.',
  'The machine needs a vault with these items: {names}. Add them with {cli} secret create and unlock with the {variable} environment variable. To run without a vault, use secret variables instead.':
    'Máy chạy cần Vault có các mục: {names}. Thêm bằng {cli} secret create, mở bằng variable environment {variable}. Không muốn mang Vault theo thì đổi sang variable bí mật.',
  '--allow-vault-scripts lets every script in the run read the vault. Keep it only if you trust those scripts.':
    'Cờ --allow-vault-scripts cho mọi script trong run đọc Vault. Chỉ giữ nó khi bạn tin các script đó.',
  'The machine needs these AWS profiles in ~/.aws: {names}.':
    'Máy chạy cần profile AWS trong ~/.aws: {names}.',
  'Questions with a preset use that preset on the other machine, even if you typed something else here: {names}. Add --answer to the command to change one.':
    'Câu có sẵn giá trị thì máy chạy dùng giá trị đó, dù trong app bạn đã gõ khác: {names}. Muốn đổi thì thêm --answer vào lệnh.',
  "These requests need someone to sign in with a browser, so the machine can't get a token by itself: {names}. Switch to Client Credentials or From a login request.":
    'Những request này phải có người đăng nhập trên trình duyệt nên máy chạy không tự lấy token được: {names}. Đổi sang Client Credentials hoặc Lấy từ request đăng nhập.',
  'The machine needs its own vault, unlocked with the {variable} environment variable.':
    'Máy chạy cần Vault của nó, mở bằng variable environment {variable}.',
  'Scripts also use items whose names are only put together while running, so they are not listed here.':
    'Script còn dùng những mục mà tên chỉ ghép được lúc chạy, nên chưa kể được ở đây.',
};
