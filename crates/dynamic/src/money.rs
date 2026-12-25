use crate::dice::Dice;
use crate::words;

const BASE58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Từ 0.00 đến 1000.00.
pub fn price(dice: &mut Dice) -> String {
    let cents = dice.int(0, 100_000);
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[derive(Clone, Copy)]
pub enum Currency {
    Code,
    Name,
    Symbol,
}

pub fn currency(dice: &mut Dice, part: Currency) -> String {
    let entry = dice.choose(words::CURRENCIES);
    entry
        .split(';')
        .nth(part as usize)
        .unwrap_or_default()
        .to_owned()
}

/// Chỉ đúng dạng, không phải địa chỉ dùng được: phần kiểm tra ở cuối là ngẫu nhiên.
pub fn bitcoin(dice: &mut Dice) -> String {
    let first = if dice.coin() { '1' } else { '3' };
    let length = dice.int(24, 33);
    format!("{first}{}", dice.chars(BASE58, length))
}

/// Độ dài và cấu trúc theo từng nước, hai chữ số kiểm tra đúng ISO 13616.
pub fn iban(dice: &mut Dice) -> String {
    let (country, layout) = dice.choose(words::IBAN_LAYOUTS).split_at(2);
    let account = dice.fill(layout);
    let remainder = format!("{account}{country}00").chars().fold(0, |sum, c| {
        let digit = c.to_digit(36).unwrap_or_default();
        (sum * if digit > 9 { 100 } else { 10 } + digit) % 97
    });
    format!("{country}{:02}{account}", 98 - remainder)
}

pub fn bic(dice: &mut Dice) -> String {
    let branch = match dice.int(0, 2) {
        0 => "",
        1 => "000",
        _ => "AAA",
    };
    let country = dice.choose(words::COUNTRY_CODES);
    let bank = dice.fill("AAAA");
    let place = dice.fill("A");
    format!("{bank}{country}{place}1{}", dice.fill(branch))
}
