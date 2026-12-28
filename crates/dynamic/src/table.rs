use crate::dice::Dice;
use crate::money::Currency;
use crate::{Dynamic, files, money, net, people, text, time, words};

/// Declared once for both the suggestion list and the generators, so the two never drift apart.
macro_rules! variables {
    (|$dice:ident| $($name:literal, $about:literal => $make:expr;)*) => {
        pub static ALL: &[Dynamic] = &[$(Dynamic { name: $name, about: $about }),*];

        /// Generates a new value. `name` includes the `$`. `None` when there is no dynamic variable of that name.
        pub fn generate(name: &str) -> Option<String> {
            generate_with(&mut Dice::new(), name)
        }

        /// Like [`generate`], drawing randomness from `dice` so the same value can be generated again.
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
    "$timestamp", "The current time, in seconds since 1970" => time::timestamp();
    "$isoTimestamp", "The current time in ISO 8601 format, UTC" => time::iso_timestamp();
    "$randomInt", "An integer from 0 to 1000" => d.int(0, 1000).to_string();
    "$randomPhoneNumber", "A 10-digit US-style phone number" => d.fill("200-200-0000");
    "$randomPhoneNumberExt", "A phone number with a one or two digit prefix" => format!("{}-{}", d.int(0, 99), d.fill("200-200-0000"));
    "$randomLocale", "A language code, such as vi or en" => d.pick(words::LOCALES);
    "$randomWords", "2 to 5 random words" => text::words(d);
    "$randomFilePath", "The path to a file" => files::path(d);
    "$randomDirectoryPath", "The path to a folder" => d.pick(words::DIRECTORIES);
    "$randomCity", "A city name" => people::city(d);
    "$randomStreetName", "A street name" => people::street_name(d);
    "$randomStreetAddress", "A house number and street name" => people::street_address(d);
    "$randomCountry", "A country name in English" => d.pick(words::COUNTRIES);
    "$randomCountryCode", "A two-letter country code" => d.pick(words::COUNTRY_CODES);
    "$randomLatitude", "A latitude from -90 to 90" => people::coordinate(d, 90);
    "$randomLongitude", "A longitude from -180 to 180" => people::coordinate(d, 180);
    "$randomColor", "A color name" => d.pick(words::COLORS);
    "$randomDepartment", "A store department, such as Books" => d.pick(words::DEPARTMENTS);
    "$randomProductName", "A full product name" => people::product_name(d);
    "$randomProductAdjective", "An adjective describing a product" => d.pick(words::PRODUCT_ADJECTIVES);
    "$randomProductMaterial", "A product material" => d.pick(words::PRODUCT_MATERIALS);
    "$randomProduct", "A kind of product, such as Chair" => d.pick(words::PRODUCTS);
    "$randomCompanyName", "A company name" => people::company_name(d);
    "$randomCompanySuffix", "A company suffix, such as Inc or LLC" => d.pick(words::COMPANY_SUFFIXES);
    "$randomCatchPhrase", "An advertising slogan" => people::catch_phrase(d);
    "$randomBs", "A business buzzword phrase" => people::business_speak(d);
    "$randomCatchPhraseAdjective", "An adjective in a slogan" => d.pick(words::CATCH_ADJECTIVES);
    "$randomCatchPhraseDescriptor", "A descriptor in a slogan" => d.pick(words::CATCH_DESCRIPTORS);
    "$randomCatchPhraseNoun", "A noun in a slogan" => d.pick(words::CATCH_NOUNS);
    "$randomBsAdjective", "A business-speak adjective" => d.pick(words::BS_ADJECTIVES);
    "$randomBsBuzz", "A business-speak verb" => d.pick(words::BS_VERBS);
    "$randomBsNoun", "A business-speak noun" => d.pick(words::BS_NOUNS);
    "$randomDatabaseColumn", "A database column name" => d.pick(words::DB_COLUMNS);
    "$randomDatabaseType", "A column data type" => d.pick(words::DB_TYPES);
    "$randomDatabaseCollation", "A string collation, such as utf8_bin" => d.pick(words::DB_COLLATIONS);
    "$randomDatabaseEngine", "A MySQL storage engine" => d.pick(words::DB_ENGINES);
    "$randomDatePast", "A time within the past year" => time::past(d);
    "$randomDateFuture", "A time within the coming year" => time::future(d);
    "$randomDateRecent", "A time within the past 24 hours" => time::recent(d);
    "$randomMonth", "A month name in English" => d.pick(time::MONTHS);
    "$randomWeekday", "A weekday name in English" => d.pick(time::WEEKDAYS);
    "$randomBankAccount", "An 8-digit account number" => d.fill("00000000");
    "$randomBankAccountName", "A kind of account, such as Savings Account" => d.pick(words::ACCOUNT_NAMES);
    "$randomCreditCardMask", "The last four digits of a card" => d.fill("0000");
    "$randomPrice", "A price from 0.00 to 1000.00" => money::price(d);
    "$randomTransactionType", "A transaction type, such as payment" => d.pick(words::TRANSACTION_TYPES);
    "$randomCurrencyCode", "A three-letter currency code" => money::currency(d, Currency::Code);
    "$randomCurrencyName", "A currency name in English" => money::currency(d, Currency::Name);
    "$randomCurrencySymbol", "A currency symbol" => money::currency(d, Currency::Symbol);
    "$randomBitcoin", "A string that looks like a bitcoin address but cannot receive funds" => money::bitcoin(d);
    "$randomBankAccountIban", "An IBAN with valid check digits" => money::iban(d);
    "$randomBankAccountBic", "A bank BIC code" => money::bic(d);
    "$randomAbbreviation", "A technical abbreviation" => d.pick(words::ABBREVIATIONS);
    "$randomAdjective", "A technical adjective" => d.pick(words::ADJECTIVES);
    "$randomNoun", "A technical noun" => d.pick(words::NOUNS);
    "$randomVerb", "A technical verb" => d.pick(words::VERBS);
    "$randomIngverb", "A technical verb ending in -ing" => d.pick(words::ING_VERBS);
    "$randomPhrase", "A technical-sounding sentence" => text::phrase(d);
    "$randomAvatarImage", "An avatar image URL" => net::avatar(d);
    "$randomImageUrl", "A 640x480 image URL" => net::image("");
    "$randomAbstractImage", "An abstract image URL" => net::image("/abstract");
    "$randomAnimalsImage", "An animal image URL" => net::image("/animals");
    "$randomBusinessImage", "A business image URL" => net::image("/business");
    "$randomCatsImage", "A cat image URL" => net::image("/cats");
    "$randomCityImage", "A city image URL" => net::image("/city");
    "$randomFoodImage", "A food image URL" => net::image("/food");
    "$randomNightlifeImage", "A nightlife image URL" => net::image("/nightlife");
    "$randomFashionImage", "A fashion image URL" => net::image("/fashion");
    "$randomPeopleImage", "A people image URL" => net::image("/people");
    "$randomNatureImage", "A nature image URL" => net::image("/nature");
    "$randomSportsImage", "A sports image URL" => net::image("/sports");
    "$randomTransportImage", "A vehicle image URL" => net::image("/transport");
    "$randomImageDataUri", "An SVG image contained in a data URI" => net::image_data_uri();
    "$randomEmail", "An email address at gmail, yahoo or hotmail" => net::email(d);
    "$randomExampleEmail", "An email address at example.com, .net or .org" => net::example_email(d);
    "$randomUserName", "A username" => net::user_name(d);
    "$randomProtocol", "http or https" => d.pick("http|https");
    "$randomUrl", "A website URL" => net::url(d);
    "$randomDomainName", "A domain name" => net::domain_name(d);
    "$randomDomainSuffix", "A domain suffix, such as com" => d.pick(words::DOMAIN_SUFFIXES);
    "$randomDomainWord", "A domain name without the suffix" => net::domain_word(d);
    "$randomIP", "An IPv4 address" => net::ipv4(d);
    "$randomIPV6", "An IPv6 address" => d.fill("hhhh:hhhh:hhhh:hhhh:hhhh:hhhh:hhhh:hhhh");
    "$randomUserAgent", "A browser User-Agent" => net::user_agent(d);
    "$randomHexColor", "A color code, such as #1a2b3c" => d.fill("#hhhhhh");
    "$randomMACAddress", "A MAC address" => d.fill("hh:hh:hh:hh:hh:hh");
    "$randomPassword", "A 15-character password" => d.chars(net::PASSWORD, 15);
    "$randomLoremWord", "One lorem ipsum word" => d.pick(words::LOREM);
    "$randomLoremWords", "Three lorem ipsum words" => text::lorem(d, " ");
    "$randomLoremSentence", "One lorem ipsum sentence" => text::sentence(d);
    "$randomLoremSlug", "Three lorem ipsum words joined by hyphens" => text::lorem(d, "-");
    "$randomLoremSentences", "2 to 6 lorem ipsum sentences" => text::sentences(d, 2, 6, " ");
    "$randomLoremParagraph", "One lorem ipsum paragraph" => text::sentences(d, 3, 6, " ");
    "$randomLoremParagraphs", "Three lorem ipsum paragraphs" => text::paragraphs(d);
    "$randomLoremText", "Lorem ipsum of any length" => text::any_lorem(d);
    "$randomLoremLines", "1 to 5 lines of lorem ipsum" => text::sentences(d, 1, 5, "\n");
    "$randomFirstName", "A first name" => d.pick(words::FIRST_NAMES);
    "$randomLastName", "A last name" => d.pick(words::LAST_NAMES);
    "$randomFullName", "A full name" => people::full_name(d);
    "$randomJobTitle", "A full job title" => people::job_title(d);
    "$randomNamePrefix", "A title before a name, such as Mrs." => d.pick(words::NAME_PREFIXES);
    "$randomNameSuffix", "A suffix after a name, such as Jr." => d.pick(words::NAME_SUFFIXES);
    "$randomJobDescriptor", "A job level, such as Senior" => d.pick(words::JOB_DESCRIPTORS);
    "$randomJobArea", "A job area, such as Marketing" => d.pick(words::JOB_AREAS);
    "$randomJobType", "A job type, such as Engineer" => d.pick(words::JOB_TYPES);
    "$randomUUID", "A UUID v4, like $guid" => d.uuid();
    "$randomBoolean", "true or false" => d.coin().to_string();
    "$randomWord", "A random word" => text::word(d);
    "$randomAlphaNumeric", "A lowercase letter or digit" => d.chars("abcdefghijklmnopqrstuvwxyz0123456789", 1);
    "$randomFileName", "A file name, including uncommon extensions" => files::name(d, words::EXTENSIONS);
    "$randomCommonFileName", "A file name with a common extension" => files::name(d, words::COMMON_EXTENSIONS);
    "$randomMimeType", "A MIME type" => d.pick(words::MIME_TYPES);
    "$randomCommonFileType", "A common file type, such as image" => d.pick(words::COMMON_TYPES);
    "$randomCommonFileExt", "A common extension, such as pdf" => d.pick(words::COMMON_EXTENSIONS);
    "$randomFileType", "A file type, including uncommon ones" => d.pick(words::TYPES);
    "$randomFileExt", "An extension, including uncommon ones" => d.pick(words::EXTENSIONS);
    "$randomSemver", "A version number like 1.2.3" => d.fill("0.0.0");
}
