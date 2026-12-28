use crate::dice::Dice;
use crate::words;

pub const PASSWORD: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_";

/// The placeimg.com service is gone, but this address is still returned for compatibility.
pub fn image(kind: &str) -> String {
    format!("http://placeimg.com/640/480{kind}")
}

pub fn user_name(dice: &mut Dice) -> String {
    let first = dice.choose(words::FIRST_NAMES);
    let last = dice.choose(words::LAST_NAMES).replace('\'', "");
    let separator = if dice.coin() { "." } else { "_" };
    // The long form is picked most: the name lists here are short, and people need names that do not
    // collide when creating many accounts.
    match dice.int(0, 9) {
        0 => format!("{first}{}", dice.int(0, 99)),
        1 => format!("{first}{separator}{last}"),
        _ => format!("{first}{separator}{last}{}", dice.int(0, 99)),
    }
}

pub fn email(dice: &mut Dice) -> String {
    format!(
        "{}@{}",
        user_name(dice),
        dice.choose(words::EMAIL_PROVIDERS)
    )
}

/// The `example.*` domains are reserved by RFC 2606; mail sent there reaches nobody.
pub fn example_email(dice: &mut Dice) -> String {
    format!("{}@example.{}", user_name(dice), dice.choose("com|net|org"))
}

pub fn domain_word(dice: &mut Dice) -> String {
    dice.choose(words::FIRST_NAMES).to_lowercase()
}

pub fn domain_name(dice: &mut Dice) -> String {
    format!(
        "{}.{}",
        domain_word(dice),
        dice.choose(words::DOMAIN_SUFFIXES)
    )
}

pub fn url(dice: &mut Dice) -> String {
    format!("{}://{}", dice.choose("http|https"), domain_name(dice))
}

pub fn ipv4(dice: &mut Dice) -> String {
    [(); 4].map(|()| dice.int(0, 255).to_string()).join(".")
}

pub fn avatar(dice: &mut Dice) -> String {
    if dice.coin() {
        return format!(
            "https://avatars.githubusercontent.com/u/{}",
            dice.int(1, 99_999_999)
        );
    }
    format!(
        "https://cloudflare-ipfs.com/ipfs/Qmd3W5DuhgHirLHGVixi6V76LhCkZUz6pnFt5AJBiyvHye/avatar/{}.jpg",
        dice.int(1, 1249)
    )
}

/// A grey 640x480 SVG image contained in the URI.
pub fn image_data_uri() -> String {
    let svg = concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="640" height="480">"#,
        r#"<rect width="100%" height="100%" fill="grey"/>"#,
        r#"<text x="320" y="240" font-size="20" text-anchor="middle" fill="white">640x480</text>"#,
        "</svg>"
    );
    let mut uri = String::from("data:image/svg+xml;charset=UTF-8,");
    for byte in svg.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            uri.push(byte.into());
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

pub fn user_agent(dice: &mut Dice) -> String {
    let windows = "Windows NT 10.0; Win64; x64";
    let mac = "Macintosh; Intel Mac OS X 10_15_7";
    let linux = "X11; Linux x86_64";
    let system = [windows, mac, linux][dice.int(0, 2) as usize];
    let chrome = format!(
        "Mozilla/5.0 ({system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{}.0.{}.{} Safari/537.36",
        dice.int(90, 140),
        dice.int(4000, 7500),
        dice.int(0, 250)
    );
    match dice.int(0, 3) {
        0 => chrome,
        1 => format!(
            "{chrome} Edg/{}.0.{}.{}",
            dice.int(90, 140),
            dice.int(800, 3500),
            dice.int(0, 99)
        ),
        2 => {
            let version = dice.int(90, 145);
            format!("Mozilla/5.0 ({system}; rv:{version}.0) Gecko/20100101 Firefox/{version}.0")
        }
        _ => format!(
            "Mozilla/5.0 ({mac}) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{}.{} Safari/605.1.15",
            dice.int(13, 18),
            dice.int(0, 6)
        ),
    }
}
