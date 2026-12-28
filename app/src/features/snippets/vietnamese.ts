import type { Dictionary } from '@/i18n';

export const vietnamese: Dictionary = {
  'Run in': 'Chạy ở',
  'Uses the quotes and line breaks that terminal expects':
    'Đổi dấu nháy và dấu nối dòng cho đúng cửa sổ lệnh',
  'Keep the method on redirect': 'Giữ method khi redirect',
  'Otherwise POST may turn into GET at the new address':
    'Không thì POST có thể thành GET ở URL mới',
  'Hide the progress meter': 'Ẩn thanh tiến độ',
  'Prints only the response, no progress or errors':
    'Chỉ in nội dung trả về, không in tiến độ hay lỗi',
  Code: 'Code',
  'Show code for the request': 'Hiện mã của request',
  'Copy as cURL': 'Sao chép thành cURL',
  "Couldn't create the cURL command": 'Chưa tạo được lệnh cURL',
  'The request has no address yet, so there is no cURL command to copy':
    'Request chưa có URL nên chưa thành lệnh cURL được',
  'cURL command copied': 'Đã sao chép lệnh cURL',
  'Only requests can be written as cURL': 'Chỉ request mới viết được thành cURL',
  'Convert a cURL command to code': 'Đổi lệnh cURL sang mã',
  'Convert a cURL command to code…': 'Đổi lệnh cURL sang mã…',
  'cURL command': 'Lệnh cURL',
  'Command shown': 'Lệnh đang xem',
  'The code will show up here': 'Mã sẽ hiện ở đây',
  'Paste a cURL command copied from a browser, some docs or a terminal.':
    'Dán lệnh cURL chép từ trình duyệt, tài liệu hay cửa sổ dòng lệnh.',
  'Code language': 'Ngôn ngữ của mã',
  'Find a language or library': 'Tìm ngôn ngữ hoặc thư viện',
  'No such language': 'Không có ngôn ngữ này',
  'Copy code': 'Sao chép code',
  'Code copied': 'Đã sao chép code',
  'Code for the request': 'Mã của request',
  "Couldn't write the code": 'Chưa viết được mã',
  'Writing the code…': 'Đang viết mã…',
  'The request has no address yet': 'Request chưa có URL',
  'Enter an address and the code shows up here.': 'Nhập URL là mã hiện ở đây.',
  'Code style': 'Cách viết mã',
  'Reset to defaults': 'Về cách viết mặc định',
  'Replace variables with values': 'Thay variable bằng giá trị',
  'When off, every {{variable}} stays as it is': 'Tắt thì giữ nguyên mọi {{biến}}',
  'Include secret values': 'Kèm giá trị bí mật',
  'Turns off when you switch to another request': 'Tự tắt khi chuyển sang request khác',
  'This code contains secret values. Anyone who has it can use your keys.':
    'Mã này kèm giá trị bí mật. Ai có nó cũng dùng được khóa của bạn.',
  'Hide them': 'Che lại',
  'Split over several lines': 'Viết trên nhiều dòng',
  'Use long flags': 'Dùng tên cờ dài',
  'For example {long} instead of {short}': 'Ví dụ {long} thay cho {short}',
  Quotes: 'Kiểu dấu nháy',
  Single: 'Nháy đơn',
  Double: 'Nháy kép',
  'Use async/await': 'Viết bằng async/await',
  'When off, uses {way}': 'Tắt thì viết bằng {way}',
  'Include the program around it': 'Kèm khung chương trình',
  'Has the imports and main function needed to run as is':
    'Có đủ import và hàm chính để chạy được ngay',
  'Indent with': 'Thụt lề bằng',
  Spaces: 'Dấu cách',
  'Characters per indent level': 'Số ký tự cho mỗi cấp thụt lề',
  'Follow redirects': 'Tự đi theo redirect',
  "As in the request's settings": 'Theo cài đặt của request',
  Yes: 'Có',
  No: 'Không',
  'Time limit, in seconds': 'Giới hạn thời gian, tính bằng giây',
  "0 means as in the request's settings": '0 là theo cài đặt của request',
  'Trim spaces around the body': 'Bỏ khoảng trắng ở hai đầu body',
  'No value yet for {names}.': 'Chưa có giá trị cho {names}.',
  'Secret variables are left as names: {names}.': 'Variable bí mật còn để tên: {names}.',
  'Sensitive values typed into the request were replaced with ****.':
    'Giá trị nhạy cảm gõ thẳng trong request đã đổi thành ****.',
  'The {login} part is computed from secrets, so it was replaced with ****.':
    'Phần authorization {login} được tính từ bí mật nên đã đổi thành ****.',
  'The {login} part is still **** because it can only be computed once every value is known.':
    'Phần authorization {login} còn là **** vì phải có đủ giá trị mới tính được.',
  "This library can't do {login}, so the code leaves it out.":
    'Thư viện này không làm được authorization {login}, nên mã chưa có phần đó.',
  'The {login} signature was computed just now and may expire in a few minutes.':
    'Chữ ký {login} vừa tính lúc này, có thể hết hạn sau ít phút.',
  'Scripts that run before sending are not part of the code.':
    'Script chạy trước khi gửi không có trong mã.',
  'When sending, the app adds saved cookies: {names}. The code leaves them out.':
    'Khi gửi, app tự kèm cookie đã lưu: {names}. Mã không có các cookie này.',
  '{names} is kept inside the request, not on this machine. Save it with the button next to the file name in the Body tab before running the code.':
    '{names} nằm ngay trong request nên chưa có trên máy. Lưu ra máy bằng nút cạnh tên file ở tab Body rồi hãy chạy mã.',
  'No file is chosen for {names}, so the code uses /path/to/file for now.':
    'Ô {names} chưa chọn file, nên mã ghi tạm /path/to/file.',
  'No file is chosen for the body, so the code uses /path/to/file for now.':
    'Body chưa chọn file, nên mã ghi tạm /path/to/file.',
  'File paths in the code start from the folder {folder}, so run it there.':
    'Đường dẫn file trong mã tính từ folder {folder}, nên hãy chạy mã ở đó.',
  'This library does not follow redirects on its own.': 'Thư viện này không tự đi theo redirect.',
  'This library always follows redirects.': 'Thư viện này luôn tự đi theo redirect.',
  'This library has no time limit.': 'Thư viện này không đặt được giới hạn thời gian.',
  'This library cannot skip checking the TLS certificate.':
    'Thư viện này không bỏ qua được bước kiểm certificate TLS.',
  'This library cannot be told to use HTTP/2.': 'Thư viện này không chọn được HTTP/2.',
  'Browsers only read files the user picks, so the page needs a file input.':
    'Trình duyệt chỉ đọc được file người dùng chọn, nên trang phải có ô chọn file.',
  'This command cannot send files in a form, so the code leaves them out.':
    'Lệnh này không gửi được file trong form, nên mã thiếu các file đó.',
  'File names and content types cannot be set for each part of the form.':
    'Không đặt được tên file hoặc kiểu nội dung riêng cho từng phần của form.',
  'The content type of text parts in the form cannot be set.':
    'Không đặt được kiểu nội dung cho phần chữ của form.',
  'This library does not accept custom methods.': 'Thư viện này không nhận method tự đặt.',
  'This library fails when a header contains accented letters.':
    'Thư viện này báo lỗi khi header có chữ có dấu.',
  'This library drops headers without a value.': 'Thư viện này bỏ mất header không có giá trị.',
  'Browsers do not let a page set some of the headers in this request, such as Cookie or Host.':
    'Trình duyệt không cho trang web tự đặt vài header của request này, như Cookie hay Host.',
  'This library drops the body of GET and HEAD.': 'Thư viện này bỏ body của GET và HEAD.',
  'The {login} token is missing, so the code has ****. Get a token and generate the code again.':
    'Token của {login} chưa có nên mã ghi ****. Lấy token rồi sinh lại mã.',
  'The AWS keys come from a profile on this machine, so the code has ****. Use the AWS SDK, or sign with the keys of whoever runs it.':
    'Khóa AWS lấy từ profile trên máy này nên mã ghi ****. Hãy dùng SDK của AWS, hoặc ký bằng khóa của người chạy mã.',
};
