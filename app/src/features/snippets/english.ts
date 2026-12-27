import type { Dictionary } from '@/i18n';

export const english: Dictionary = {
  'Chạy ở': 'Run in',
  'Đổi dấu nháy và dấu nối dòng cho đúng cửa sổ lệnh':
    'Uses the quotes and line breaks that terminal expects',
  'Giữ method khi chuyển hướng': 'Keep the method on redirect',
  'Không thì POST có thể thành GET ở địa chỉ mới':
    'Otherwise POST may turn into GET at the new address',
  'Ẩn thanh tiến độ': 'Hide the progress meter',
  'Chỉ in nội dung trả về, không in tiến độ hay lỗi':
    'Prints only the response, no progress or errors',
  Mã: 'Code',
  'Hiện mã của request': 'Show code for the request',
  'Sao chép thành cURL': 'Copy as cURL',
  'Chưa tạo được lệnh cURL': "Couldn't create the cURL command",
  'Request chưa có địa chỉ nên chưa thành lệnh cURL được':
    'The request has no address yet, so there is no cURL command to copy',
  'Đã sao chép lệnh cURL': 'cURL command copied',
  'Chỉ request mới viết được thành cURL': 'Only requests can be written as cURL',
  'Đổi lệnh cURL sang mã': 'Convert a cURL command to code',
  'Đổi lệnh cURL sang mã…': 'Convert a cURL command to code…',
  'Lệnh cURL': 'cURL command',
  'Lệnh đang xem': 'Command shown',
  'Mã sẽ hiện ở đây': 'The code will show up here',
  'Dán lệnh cURL chép từ trình duyệt, tài liệu hay cửa sổ dòng lệnh.':
    'Paste a cURL command copied from a browser, some docs or a terminal.',
  'Ngôn ngữ của mã': 'Code language',
  'Tìm ngôn ngữ hoặc thư viện': 'Find a language or library',
  'Không có ngôn ngữ này': 'No such language',
  'Sao chép mã': 'Copy code',
  'Đã sao chép mã': 'Code copied',
  'Mã của request': 'Code for the request',
  'Chưa viết được mã': "Couldn't write the code",
  'Đang viết mã…': 'Writing the code…',
  'Request chưa có địa chỉ': 'The request has no address yet',
  'Nhập địa chỉ là mã hiện ở đây.': 'Enter an address and the code shows up here.',
  'Cách viết mã': 'Code style',
  'Về cách viết mặc định': 'Reset to defaults',
  'Thay biến bằng giá trị': 'Replace variables with values',
  'Tắt thì giữ nguyên mọi {{biến}}': 'When off, every {{variable}} stays as it is',
  'Kèm giá trị bí mật': 'Include secret values',
  'Tự tắt khi chuyển sang request khác': 'Turns off when you switch to another request',
  'Mã này kèm giá trị bí mật. Ai có nó cũng dùng được khóa của bạn.':
    'This code contains secret values. Anyone who has it can use your keys.',
  'Giấu đi': 'Hide them',
  'Viết trên nhiều dòng': 'Split over several lines',
  'Dùng tên cờ dài': 'Use long flags',
  'Ví dụ {long} thay cho {short}': 'For example {long} instead of {short}',
  'Kiểu dấu nháy': 'Quotes',
  'Nháy đơn': 'Single',
  'Nháy kép': 'Double',
  'Viết bằng async/await': 'Use async/await',
  'Tắt thì viết bằng {way}': 'When off, uses {way}',
  'Kèm khung chương trình': 'Include the program around it',
  'Có đủ import và hàm chính để chạy được ngay':
    'Has the imports and main function needed to run as is',
  'Thụt lề bằng': 'Indent with',
  'Dấu cách': 'Spaces',
  'Số ký tự cho mỗi cấp thụt lề': 'Characters per indent level',
  'Đi theo chuyển hướng': 'Follow redirects',
  'Theo cài đặt của request': "As in the request's settings",
  Có: 'Yes',
  Không: 'No',
  'Giới hạn thời gian, tính bằng giây': 'Time limit, in seconds',
  '0 là theo cài đặt của request': "0 means as in the request's settings",
  'Bỏ khoảng trắng ở hai đầu body': 'Trim spaces around the body',
  'Chưa có giá trị cho {names}.': 'No value yet for {names}.',
  'Biến bí mật còn để tên: {names}.': 'Secret variables are left as names: {names}.',
  'Giá trị nhạy cảm gõ thẳng trong request đã đổi thành ****.':
    'Sensitive values typed into the request were replaced with ****.',
  'Phần xác thực {login} được tính từ bí mật nên đã đổi thành ****.':
    'The {login} part is computed from secrets, so it was replaced with ****.',
  'Phần xác thực {login} còn là **** vì phải có đủ giá trị mới tính được.':
    'The {login} part is still **** because it can only be computed once every value is known.',
  'Thư viện này không làm được xác thực {login}, nên mã chưa có phần đó.':
    "This library can't do {login}, so the code leaves it out.",
  'Chữ ký {login} vừa tính lúc này, có thể hết hạn sau ít phút.':
    'The {login} signature was computed just now and may expire in a few minutes.',
  'Script chạy trước khi gửi không có trong mã.':
    'Scripts that run before sending are not part of the code.',
  'Khi gửi, app tự kèm cookie đã lưu: {names}. Mã không có các cookie này.':
    'When sending, the app adds saved cookies: {names}. The code leaves them out.',
  '{names} nằm ngay trong request nên chưa có trên máy. Lưu ra máy bằng nút cạnh tên file ở tab Body rồi hãy chạy mã.':
    '{names} is kept inside the request, not on this computer. Save it with the button next to the file name in the Body tab before running the code.',
  'Ô {names} chưa chọn file, nên mã ghi tạm /path/to/file.':
    'No file is chosen for {names}, so the code uses /path/to/file for now.',
  'Body chưa chọn file, nên mã ghi tạm /path/to/file.':
    'No file is chosen for the body, so the code uses /path/to/file for now.',
  'Đường dẫn file trong mã tính từ thư mục {folder}, nên hãy chạy mã ở đó.':
    'File paths in the code start from the folder {folder}, so run it there.',
  'Thư viện này không tự đi theo chuyển hướng.':
    'This library does not follow redirects on its own.',
  'Thư viện này luôn tự đi theo chuyển hướng.': 'This library always follows redirects.',
  'Thư viện này không đặt được giới hạn thời gian.': 'This library has no time limit.',
  'Thư viện này không bỏ qua được bước kiểm chứng chỉ TLS.':
    'This library cannot skip checking the TLS certificate.',
  'Thư viện này không chọn được HTTP/2.': 'This library cannot be told to use HTTP/2.',
  'Trình duyệt chỉ đọc được file người dùng chọn, nên trang phải có ô chọn file.':
    'Browsers only read files the user picks, so the page needs a file input.',
  'Lệnh này không gửi được file trong form, nên mã thiếu các file đó.':
    'This command cannot send files in a form, so the code leaves them out.',
  'Không đặt được tên file hoặc kiểu nội dung riêng cho từng phần của form.':
    'File names and content types cannot be set for each part of the form.',
  'Không đặt được kiểu nội dung cho phần chữ của form.':
    'The content type of text parts in the form cannot be set.',
  'Thư viện này không nhận method tự đặt.': 'This library does not accept custom methods.',
  'Thư viện này báo lỗi khi header có chữ có dấu.':
    'This library fails when a header contains accented letters.',
  'Thư viện này bỏ mất header không có giá trị.': 'This library drops headers without a value.',
  'Trình duyệt không cho trang web tự đặt vài header của request này, như Cookie hay Host.':
    'Browsers do not let a page set some of the headers in this request, such as Cookie or Host.',
  'Thư viện này bỏ body của GET và HEAD.': 'This library drops the body of GET and HEAD.',
  'Token của {login} chưa có nên mã ghi ****. Lấy token rồi sinh lại mã.':
    'The {login} token is missing, so the code has ****. Get a token and generate the code again.',
  'Khóa AWS lấy từ profile trên máy này nên mã ghi ****. Hãy dùng SDK của AWS, hoặc ký bằng khóa của người chạy mã.':
    'The AWS keys come from a profile on this computer, so the code has ****. Use the AWS SDK, or sign with the keys of whoever runs it.',
};
