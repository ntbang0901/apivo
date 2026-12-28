//! Currencies and banking.

pub const ACCOUNT_NAMES: &str = "\
    Business Account|Checking Account|Credit Card Account|Home Loan Account|\
    Investment Account|Joint Account|Payroll Account|Personal Loan Account|\
    Retirement Account|Savings Account|Student Loan Account|Trust Account";

pub const TRANSACTION_TYPES: &str = "\
    deposit|withdrawal|payment|invoice";

/// Each entry is a code, a name and a symbol.
pub const CURRENCIES: &str = "\
    AED;UAE Dirham;AED|ARS;Argentine Peso;$|AUD;Australian Dollar;A$|BDT;Taka;৳|\
    BGN;Bulgarian Lev;лв|BRL;Brazilian Real;R$|CAD;Canadian Dollar;C$|\
    CHF;Swiss Franc;CHF|CLP;Chilean Peso;$|CNY;Yuan Renminbi;¥|COP;Colombian Peso;$|\
    CRC;Costa Rican Colon;₡|CZK;Czech Koruna;Kč|DKK;Danish Krone;kr|EGP;Egyptian Pound;£|\
    EUR;Euro;€|GBP;Pound Sterling;£|GEL;Lari;₾|GHS;Ghana Cedi;₵|GTQ;Quetzal;Q|\
    HKD;Hong Kong Dollar;HK$|HUF;Forint;Ft|IDR;Rupiah;Rp|ILS;New Israeli Sheqel;₪|\
    INR;Indian Rupee;₹|ISK;Iceland Krona;kr|JPY;Yen;¥|KES;Kenyan Shilling;KSh|KHR;Riel;៛|\
    KRW;Won;₩|KZT;Tenge;₸|LAK;Kip;₭|LKR;Sri Lanka Rupee;₨|MNT;Tugrik;₮|\
    MXN;Mexican Peso;$|MYR;Malaysian Ringgit;RM|NGN;Naira;₦|NOK;Norwegian Krone;kr|\
    NZD;New Zealand Dollar;NZ$|PEN;Sol;S/.|PHP;Philippine Peso;₱|PKR;Pakistan Rupee;₨|\
    PLN;Zloty;zł|PYG;Guarani;₲|RON;Romanian Leu;lei|SAR;Saudi Riyal;﷼|\
    SEK;Swedish Krona;kr|SGD;Singapore Dollar;S$|THB;Baht;฿|TOP;Pa'anga;T$|\
    TRY;Turkish Lira;₺|TWD;New Taiwan Dollar;NT$|UAH;Hryvnia;₴|USD;US Dollar;$|\
    UYU;Peso Uruguayo;$U|VND;Dong;₫|ZAR;Rand;R";

/// The first two letters are the country code; then `0` is a digit, `A` a letter, `X` a letter or digit.
/// The two check digits are inserted after the country code when generating.
pub const IBAN_LAYOUTS: &str = "\
    AD00000000XXXXXXXXXXXX|AT0000000000000000|BE000000000000|CH00000XXXXXXXXXXXX|\
    CZ00000000000000000000|DE000000000000000000|DK00000000000000|EE0000000000000000|\
    ES00000000000000000000|FI00000000000000|FR0000000000XXXXXXXXXXX00|\
    GBAAAA00000000000000|HR00000000000000000|HU000000000000000000000000|\
    IEAAAA00000000000000|LT0000000000000000|LU000XXXXXXXXXXXXX|LVAAAAXXXXXXXXXXXXX|\
    MTAAAA00000XXXXXXXXXXXXXXXXXX|NLAAAA0000000000|NO00000000000|\
    PL000000000000000000000000|PT000000000000000000000|ROAAAAXXXXXXXXXXXXXXXX|\
    SE00000000000000000000|SI000000000000000|SK00000000000000000000";
