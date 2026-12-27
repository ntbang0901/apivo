use crate::dice::Dice;
use crate::money::Currency;
use crate::{Dynamic, files, money, net, people, text, time, words};

/// Khai báo một lần cho cả danh sách gợi ý lẫn cách sinh, để hai bên không bao giờ lệch nhau.
macro_rules! variables {
    (|$dice:ident| $($name:literal, $about:literal => $make:expr;)*) => {
        pub static ALL: &[Dynamic] = &[$(Dynamic { name: $name, about: $about }),*];

        /// Sinh một giá trị mới. `name` gồm cả dấu `$`. `None` khi không có biến động nào tên như vậy.
        pub fn generate(name: &str) -> Option<String> {
            generate_with(&mut Dice::new(), name)
        }

        /// Như [`generate`], lấy ngẫu nhiên từ `dice` để lần sau sinh lại được đúng giá trị đó.
        pub fn generate_with($dice: &mut Dice, name: &str) -> Option<String> {
            Some(match name {
                $($name => $make,)*
                _ => return None,
            })
        }
    };
}

variables! { |d|
    "$guid", "UUID v4" => d.uuid();
    "$timestamp", "Thời điểm hiện tại, tính bằng giây từ 1970" => time::timestamp();
    "$isoTimestamp", "Thời điểm hiện tại dạng ISO 8601, giờ UTC" => time::iso_timestamp();
    "$randomInt", "Số nguyên từ 0 đến 1000" => d.int(0, 1000).to_string();
    "$randomPhoneNumber", "Số điện thoại 10 chữ số kiểu Mỹ" => d.fill("200-200-0000");
    "$randomPhoneNumberExt", "Số điện thoại có thêm mã một hoặc hai chữ số ở đầu" => format!("{}-{}", d.int(0, 99), d.fill("200-200-0000"));
    "$randomLocale", "Mã ngôn ngữ, như vi hoặc en" => d.pick(words::LOCALES);
    "$randomWords", "Từ 2 đến 5 từ bất kỳ" => text::words(d);
    "$randomFilePath", "Đường dẫn tới một file" => files::path(d);
    "$randomDirectoryPath", "Đường dẫn tới một thư mục" => d.pick(words::DIRECTORIES);
    "$randomCity", "Tên thành phố" => people::city(d);
    "$randomStreetName", "Tên đường" => people::street_name(d);
    "$randomStreetAddress", "Số nhà và tên đường" => people::street_address(d);
    "$randomCountry", "Tên nước bằng tiếng Anh" => d.pick(words::COUNTRIES);
    "$randomCountryCode", "Mã nước hai chữ cái" => d.pick(words::COUNTRY_CODES);
    "$randomLatitude", "Vĩ độ từ -90 đến 90" => people::coordinate(d, 90);
    "$randomLongitude", "Kinh độ từ -180 đến 180" => people::coordinate(d, 180);
    "$randomColor", "Tên màu" => d.pick(words::COLORS);
    "$randomDepartment", "Tên gian hàng, như Books" => d.pick(words::DEPARTMENTS);
    "$randomProductName", "Tên sản phẩm đầy đủ" => people::product_name(d);
    "$randomProductAdjective", "Tính từ mô tả sản phẩm" => d.pick(words::PRODUCT_ADJECTIVES);
    "$randomProductMaterial", "Chất liệu sản phẩm" => d.pick(words::PRODUCT_MATERIALS);
    "$randomProduct", "Loại sản phẩm, như Chair" => d.pick(words::PRODUCTS);
    "$randomCompanyName", "Tên công ty" => people::company_name(d);
    "$randomCompanySuffix", "Đuôi tên công ty, như Inc hoặc LLC" => d.pick(words::COMPANY_SUFFIXES);
    "$randomCatchPhrase", "Khẩu hiệu quảng cáo" => people::catch_phrase(d);
    "$randomBs", "Cụm từ sáo rỗng kiểu kinh doanh" => people::business_speak(d);
    "$randomCatchPhraseAdjective", "Tính từ trong khẩu hiệu" => d.pick(words::CATCH_ADJECTIVES);
    "$randomCatchPhraseDescriptor", "Từ bổ nghĩa trong khẩu hiệu" => d.pick(words::CATCH_DESCRIPTORS);
    "$randomCatchPhraseNoun", "Danh từ trong khẩu hiệu" => d.pick(words::CATCH_NOUNS);
    "$randomBsAdjective", "Tính từ kiểu kinh doanh" => d.pick(words::BS_ADJECTIVES);
    "$randomBsBuzz", "Động từ kiểu kinh doanh" => d.pick(words::BS_VERBS);
    "$randomBsNoun", "Danh từ kiểu kinh doanh" => d.pick(words::BS_NOUNS);
    "$randomDatabaseColumn", "Tên cột trong cơ sở dữ liệu" => d.pick(words::DB_COLUMNS);
    "$randomDatabaseType", "Kiểu dữ liệu của cột" => d.pick(words::DB_TYPES);
    "$randomDatabaseCollation", "Bảng mã so sánh chuỗi, như utf8_bin" => d.pick(words::DB_COLLATIONS);
    "$randomDatabaseEngine", "Engine lưu trữ của MySQL" => d.pick(words::DB_ENGINES);
    "$randomDatePast", "Thời điểm trong một năm vừa qua" => time::past(d);
    "$randomDateFuture", "Thời điểm trong một năm tới" => time::future(d);
    "$randomDateRecent", "Thời điểm trong 24 giờ vừa qua" => time::recent(d);
    "$randomMonth", "Tên tháng bằng tiếng Anh" => d.pick(time::MONTHS);
    "$randomWeekday", "Tên thứ trong tuần bằng tiếng Anh" => d.pick(time::WEEKDAYS);
    "$randomBankAccount", "Số tài khoản 8 chữ số" => d.fill("00000000");
    "$randomBankAccountName", "Loại tài khoản, như Savings Account" => d.pick(words::ACCOUNT_NAMES);
    "$randomCreditCardMask", "Bốn số cuối của thẻ" => d.fill("0000");
    "$randomPrice", "Giá tiền từ 0.00 đến 1000.00" => money::price(d);
    "$randomTransactionType", "Loại giao dịch, như payment" => d.pick(words::TRANSACTION_TYPES);
    "$randomCurrencyCode", "Mã tiền tệ ba chữ cái" => money::currency(d, Currency::Code);
    "$randomCurrencyName", "Tên tiền tệ bằng tiếng Anh" => money::currency(d, Currency::Name);
    "$randomCurrencySymbol", "Ký hiệu tiền tệ" => money::currency(d, Currency::Symbol);
    "$randomBitcoin", "Chuỗi có dạng địa chỉ bitcoin, không dùng để nhận tiền được" => money::bitcoin(d);
    "$randomBankAccountIban", "Số IBAN có chữ số kiểm tra đúng" => money::iban(d);
    "$randomBankAccountBic", "Mã BIC của ngân hàng" => money::bic(d);
    "$randomAbbreviation", "Chữ viết tắt kỹ thuật" => d.pick(words::ABBREVIATIONS);
    "$randomAdjective", "Tính từ kỹ thuật" => d.pick(words::ADJECTIVES);
    "$randomNoun", "Danh từ kỹ thuật" => d.pick(words::NOUNS);
    "$randomVerb", "Động từ kỹ thuật" => d.pick(words::VERBS);
    "$randomIngverb", "Động từ kỹ thuật dạng -ing" => d.pick(words::ING_VERBS);
    "$randomPhrase", "Câu nói nghe có vẻ kỹ thuật" => text::phrase(d);
    "$randomAvatarImage", "URL ảnh đại diện" => net::avatar(d);
    "$randomImageUrl", "URL ảnh 640x480" => net::image("");
    "$randomAbstractImage", "URL ảnh trừu tượng" => net::image("/abstract");
    "$randomAnimalsImage", "URL ảnh động vật" => net::image("/animals");
    "$randomBusinessImage", "URL ảnh công việc" => net::image("/business");
    "$randomCatsImage", "URL ảnh mèo" => net::image("/cats");
    "$randomCityImage", "URL ảnh thành phố" => net::image("/city");
    "$randomFoodImage", "URL ảnh món ăn" => net::image("/food");
    "$randomNightlifeImage", "URL ảnh cuộc sống về đêm" => net::image("/nightlife");
    "$randomFashionImage", "URL ảnh thời trang" => net::image("/fashion");
    "$randomPeopleImage", "URL ảnh người" => net::image("/people");
    "$randomNatureImage", "URL ảnh thiên nhiên" => net::image("/nature");
    "$randomSportsImage", "URL ảnh thể thao" => net::image("/sports");
    "$randomTransportImage", "URL ảnh xe cộ" => net::image("/transport");
    "$randomImageDataUri", "Ảnh SVG nằm gọn trong một data URI" => net::image_data_uri();
    "$randomEmail", "Địa chỉ email ở gmail, yahoo hoặc hotmail" => net::email(d);
    "$randomExampleEmail", "Địa chỉ email ở example.com, .net hoặc .org" => net::example_email(d);
    "$randomUserName", "Tên đăng nhập" => net::user_name(d);
    "$randomProtocol", "http hoặc https" => d.pick("http|https");
    "$randomUrl", "URL của một trang web" => net::url(d);
    "$randomDomainName", "Tên miền" => net::domain_name(d);
    "$randomDomainSuffix", "Đuôi tên miền, như com" => d.pick(words::DOMAIN_SUFFIXES);
    "$randomDomainWord", "Tên miền không có đuôi" => net::domain_word(d);
    "$randomIP", "Địa chỉ IPv4" => net::ipv4(d);
    "$randomIPV6", "Địa chỉ IPv6" => d.fill("hhhh:hhhh:hhhh:hhhh:hhhh:hhhh:hhhh:hhhh");
    "$randomUserAgent", "User-Agent của trình duyệt" => net::user_agent(d);
    "$randomHexColor", "Mã màu, như #1a2b3c" => d.fill("#hhhhhh");
    "$randomMACAddress", "Địa chỉ MAC" => d.fill("hh:hh:hh:hh:hh:hh");
    "$randomPassword", "Mật khẩu 15 ký tự" => d.chars(net::PASSWORD, 15);
    "$randomLoremWord", "Một từ lorem ipsum" => d.pick(words::LOREM);
    "$randomLoremWords", "Ba từ lorem ipsum" => text::lorem(d, " ");
    "$randomLoremSentence", "Một câu lorem ipsum" => text::sentence(d);
    "$randomLoremSlug", "Ba từ lorem ipsum nối bằng dấu gạch ngang" => text::lorem(d, "-");
    "$randomLoremSentences", "Từ 2 đến 6 câu lorem ipsum" => text::sentences(d, 2, 6, " ");
    "$randomLoremParagraph", "Một đoạn lorem ipsum" => text::sentences(d, 3, 6, " ");
    "$randomLoremParagraphs", "Ba đoạn lorem ipsum" => text::paragraphs(d);
    "$randomLoremText", "Lorem ipsum dài ngắn bất kỳ" => text::any_lorem(d);
    "$randomLoremLines", "Từ 1 đến 5 dòng lorem ipsum" => text::sentences(d, 1, 5, "\n");
    "$randomFirstName", "Tên người" => d.pick(words::FIRST_NAMES);
    "$randomLastName", "Họ" => d.pick(words::LAST_NAMES);
    "$randomFullName", "Họ tên đầy đủ" => people::full_name(d);
    "$randomJobTitle", "Chức danh đầy đủ" => people::job_title(d);
    "$randomNamePrefix", "Danh xưng đứng trước tên, như Mrs." => d.pick(words::NAME_PREFIXES);
    "$randomNameSuffix", "Phần đứng sau tên, như Jr." => d.pick(words::NAME_SUFFIXES);
    "$randomJobDescriptor", "Cấp bậc công việc, như Senior" => d.pick(words::JOB_DESCRIPTORS);
    "$randomJobArea", "Mảng công việc, như Marketing" => d.pick(words::JOB_AREAS);
    "$randomJobType", "Loại công việc, như Engineer" => d.pick(words::JOB_TYPES);
    "$randomUUID", "UUID v4, giống $guid" => d.uuid();
    "$randomBoolean", "true hoặc false" => d.coin().to_string();
    "$randomWord", "Một từ bất kỳ" => text::word(d);
    "$randomAlphaNumeric", "Một chữ cái thường hoặc chữ số" => d.chars("abcdefghijklmnopqrstuvwxyz0123456789", 1);
    "$randomFileName", "Tên file, có cả phần mở rộng ít gặp" => files::name(d, words::EXTENSIONS);
    "$randomCommonFileName", "Tên file với phần mở rộng hay gặp" => files::name(d, words::COMMON_EXTENSIONS);
    "$randomMimeType", "Kiểu MIME" => d.pick(words::MIME_TYPES);
    "$randomCommonFileType", "Loại file hay gặp, như image" => d.pick(words::COMMON_TYPES);
    "$randomCommonFileExt", "Phần mở rộng hay gặp, như pdf" => d.pick(words::COMMON_EXTENSIONS);
    "$randomFileType", "Loại file, có cả loại ít gặp" => d.pick(words::TYPES);
    "$randomFileExt", "Phần mở rộng, có cả loại ít gặp" => d.pick(words::EXTENSIONS);
    "$randomSemver", "Số phiên bản dạng 1.2.3" => d.fill("0.0.0");
}
