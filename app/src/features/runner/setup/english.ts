import type { Dictionary } from '@/i18n';

export const setupEnglish: Dictionary = {
  'Số vòng': 'Iterations',
  'File dữ liệu': 'Data file',
  'Cách chạy': 'Run settings',
  'Số vòng chạy cùng lúc': 'Iterations at the same time',
  'Chạy cùng những request này từ dòng lệnh, đọc thẳng file của workspace.':
    'Runs these same requests from the command line, straight from the workspace files.',
  'Ghi thêm báo cáo JUnit': 'Also write a JUnit report',
  'Chạy trong thư mục workspace: {folder}': 'Run it in the workspace folder: {folder}',
  'Đặt biến môi trường trên máy chạy trước: {names}. Giá trị bí mật không có trong file.':
    'Set these environment variables on the machine first: {names}. Secret values are not in the files.',
  'Dòng lệnh dùng giá trị trong file, không thấy giá trị riêng trên máy này của: {names}.':
    "The command uses the values in the files. It can't see this machine's own values of: {names}.",
  'Phần chạy cùng lúc trong một vòng chỉ có tác dụng khi lưu thành cách chạy có tên.':
    'Requests run side by side within an iteration only when the settings are saved under a name.',
  'Mỗi collection một lệnh, nên biến không truyền từ collection trước sang sau.':
    "There is one command per collection, so variables don't carry over from one to the next.",
  'Cookie đang có trong app không theo sang, lệnh bắt đầu với kho cookie trống.':
    "Cookies in the app don't come along. The command starts with an empty cookie jar.",
  'Proxy đặt trong app không theo sang. Thêm --proxy nếu máy chạy cần.':
    "The app's proxy doesn't come along. Add --proxy if the machine needs one.",
  'Chứng chỉ client đặt trong app không theo sang. Thêm --ssl-client-cert nếu cần.':
    "The app's client certificates don't come along. Add --ssl-client-cert if needed.",
  'File dữ liệu nằm ngoài workspace, nên máy khác sẽ không có file đó.':
    "The data file is outside the workspace, so other machines won't have it.",
  'Không dùng được file này': "Can't use this file",
  'Chọn file dữ liệu': 'Choose a data file',
  'Đọc lại file': 'Read the file again',
  'Bỏ file dữ liệu': 'Remove the data file',
  'Chọn file CSV hoặc JSON…': 'Choose a CSV or JSON file…',
  'Chạy {count} vòng, mỗi vòng một dòng.':
    'Runs {count} {count:iteration|iterations}, one per row.',
  'Chỉ dùng {count} dòng đầu trong {total} dòng.': 'Uses only the first {count} of {total} rows.',
  'Dữ liệu có {total} dòng, hết thì quay lại dòng đầu.':
    'The data has {total} {total:row|rows}, then starts over from the first one.',
  'Dữ liệu có {total} dòng, các vòng sau đó dùng lại dòng cuối.':
    'The data has {total} {total:row|rows}, later iterations reuse the last one.',
  'Dữ liệu cho từng vòng': 'Data for each iteration',
  'File CSV hoặc JSON': 'CSV or JSON file',
  'Vòng nhiều hơn số dòng': 'More iterations than rows',
  'Dùng lại dòng cuối': 'Reuse the last row',
  'Quay lại dòng đầu': 'Start over',
  'Dừng khi hết dòng': 'Stop when rows run out',
  '{rows} dòng, {columns} cột': '{rows} {rows:row|rows}, {columns} {columns:column|columns}',
  '{count} dòng có số ô khác số cột, đầu tiên là dòng {first}. Ô thừa bị bỏ, ô thiếu thì không có biến.':
    "{count} {count:line has|lines have} a different number of cells than the header, starting with line {first}. Extra cells are dropped, and missing cells don't become variables.",
  'Xem cả bảng': 'Show the whole table',
  '{path}, {count} dòng đầu trong {total} dòng': '{path}, first {count} of {total} rows',
  'Các dòng của file': 'Rows of the file',
  Vòng: 'Iteration',
  'Khi có request hỏng': 'When a request fails',
  'Lúc đó thì': 'Then',
  'Chạy tiếp tới hết': 'Keep going to the end',
  'Dừng khi không gửi được': "Stop when it can't be sent",
  'Hoặc khi script lỗi. Phép kiểm tra hỏng thì vẫn chạy tiếp.':
    'Or when a script breaks. Failed tests do not stop the run.',
  'Dừng ở chỗ hỏng đầu tiên': 'Stop at the first failure',
  lần: 'times',
  'Cách nhau': 'Wait between',
  'Gửi lại tới khi mọi phép kiểm tra đạt, để chờ một việc chạy nền xong.':
    'Sends again until every test passes, useful when waiting for a background job.',
  'Mã từ 400 trở lên cũng là hỏng': 'Status 400 and up also counts as failed',
  'Nhịp chạy': 'Pace',
  'Nghỉ giữa hai request': 'Delay between requests',
  'Tối đa cho cả lần chạy': 'Time limit for the run',
  'Không giới hạn': 'No limit',
  'Mỗi vòng dùng một bản biến riêng, không thấy vòng khác sửa gì.':
    "Each iteration has its own copy of the variables and can't see changes from others.",
  'Nhãn của request chạy cùng lúc trong một vòng': 'Tags of requests that run side by side',
  'Cookie và biến': 'Cookies and variables',
  'Dùng chung với các request khác': 'Share with other requests',
  'Bắt đầu với kho trống': 'Start with an empty jar',
  'Các vòng chạy cùng lúc dùng chung cookie': 'Parallel iterations share cookies',
  'Giữ những gì script đổi trong biến': 'Keep variable changes made by scripts',
  'Giữ kết quả': 'What to keep',
  'Giữ tất cả': 'Keep all',
  'Chỉ giữ của request hỏng': 'Only for failed requests',
  'Không giữ': "Don't keep",
  'Nhẹ nhất, dành cho lần chạy rất lớn.': 'Lightest, for very large runs.',
  'Không dùng môi trường nào': 'No environment',
  'Đang bật: {name}': 'Active: {name}',
  'Theo app, đang chưa bật cái nào': 'Same as the app, none active now',
  'Đổi môi trường của app thì lần chạy sau đổi theo.': "Follows the app's active environment.",
  'Chỉ chạy mục này': 'Run only this',
  'Đưa lên đầu': 'Move to top',
  'Đưa xuống cuối': 'Move to bottom',
  'Chạy cùng lúc với mục đứng cạnh': 'Run side by side with its neighbors',
  'Request sẽ chạy': 'Requests to run',
  '{count}/{total} request': '{count}/{total} {total:request|requests}',
  'Bỏ qua {count} mục {name}, chưa chạy được cả bộ.':
    "Skipping {count} {name} {count:item|items}: collection runs can't run them yet.",
  'Về thứ tự trong cây': 'Back to tree order',
  'Không request nào mang nhãn đã chọn': 'No request has the chosen tags',
  'Bỏ bớt nhãn trong ô Nhãn ở trên.': 'Remove some tags in the Tags menu above.',
  'Thêm request vào collection rồi quay lại đây.':
    'Add requests to the collection, then come back.',
  'Chưa có gì chạy được ở đây': 'Nothing here can be run yet',
  'Chạy cả bộ mới chạy được request HTTP. Loại khác thì mở ra rồi gọi từng cái.':
    'Collection runs only handle HTTP requests for now. Open other kinds and call them one by one.',
  'cùng lúc': 'side by side',
  'Chưa có nhãn nào': 'No tags yet',
  'Thêm nhãn cho folder ở mục Tổng quan, cho request ở mục Tài liệu.':
    'Add tags to folders under Overview and to requests under Docs.',
  'Chỉ chạy nhãn': 'Run only tags',
  'Bỏ lọc theo nhãn': 'Clear tag filter',
  'Chưa lưu được cách chạy': "Couldn't save the run settings",
  'Lưu cách chạy': 'Save run settings',
  'Ví dụ: Kiểm tra nhanh': 'Example: Smoke test',
  'Tên này đã có rồi': 'This name is taken',
  'Đã lưu “{name}” vào collection': 'Saved “{name}” in the collection',
  'Dòng lệnh chạy được bằng --run "{name}".': 'The command line runs it with --run "{name}".',
  'Đổi tên cách chạy': 'Rename run settings',
  'Đã xóa cách chạy “{name}”': 'Deleted “{name}”',
  'Cách chạy đã lưu': 'Saved settings',
  'Lưu thay đổi vào “{name}”': 'Save changes to “{name}”',
  'Lưu thành cách chạy mới…': 'Save as new…',
  'Về mặc định': 'Back to defaults',
  'Xóa “{name}”': 'Delete “{name}”',
  'đã sửa': 'edited',
  'Chạy collection dùng nội dung đã lưu trong file.':
    'Collection runs use what is saved in the files.',
  'Chưa chạy được': "Couldn't start the run",
  'Chưa dừng được': "Couldn't stop the run",
  'Nhiều vòng cùng lúc thì chỉ giữ biến của vòng cuối đã xong, và bấm Dừng giữa chừng thì không giữ gì của collection đang chạy.':
    'With several rounds together, only the last finished round keeps its variables, and pressing Stop keeps nothing from the collection still running.',
  'Đặt câu trả lời vào biến môi trường trên máy chạy trước: {names}. Câu trả lời không nằm trong lệnh.':
    'Set the answers in environment variables on the machine first: {names}. The answers are not part of the command.',
  'Máy chạy cần két có các mục: {names}. Thêm bằng s1post secret create, mở bằng biến môi trường S1POST_VAULT_PASSWORD. Không muốn mang két theo thì đổi sang biến bí mật.':
    'The machine needs a vault with these items: {names}. Add them with s1post secret create and unlock with the S1POST_VAULT_PASSWORD environment variable. To run without a vault, use secret variables instead.',
  'Cờ --allow-vault-scripts cho mọi script trong lần chạy đọc két. Chỉ giữ nó khi bạn tin các script đó.':
    '--allow-vault-scripts lets every script in the run read the vault. Keep it only if you trust those scripts.',
  'Máy chạy cần profile AWS trong ~/.aws: {names}.':
    'The machine needs these AWS profiles in ~/.aws: {names}.',
  'Câu có sẵn giá trị thì máy chạy dùng giá trị đó, dù trong app bạn đã gõ khác: {names}. Muốn đổi thì thêm --answer vào lệnh.':
    'Questions with a preset use that preset on the other machine, even if you typed something else here: {names}. Add --answer to the command to change one.',
  'Những request này phải có người đăng nhập trên trình duyệt nên máy chạy không tự lấy token được: {names}. Đổi sang Client Credentials hoặc Lấy từ request đăng nhập.':
    'These requests need someone to sign in with a browser, so the machine cannot get a token by itself: {names}. Switch to Client Credentials or From a login request.',
  'Máy chạy cần két của nó, mở bằng biến môi trường S1POST_VAULT_PASSWORD.':
    'The machine needs its own vault, unlocked with the S1POST_VAULT_PASSWORD environment variable.',
  'Script còn dùng những mục mà tên chỉ ghép được lúc chạy, nên chưa kể được ở đây.':
    'Scripts also use items whose names are only put together while running, so they are not listed here.',
};
