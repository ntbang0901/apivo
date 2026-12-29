//! `CryptoJS` takes salts, keys and padding from the operating system, and still reads old data.

mod support;

use support::{error_of, run};

async fn printed_by(source: &str) -> String {
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    host.printed()
}

/// A script that pins `Math.random` must not pin what `CryptoJS` draws.
const STUBBED: &str = "Math.random = () => 0.5;
    const distinct = (make) => new Set(Array.from({ length: 20 }, make)).size;";

#[tokio::test]
async fn keys_do_not_come_from_math_random() {
    let source = format!(
        "{STUBBED}
         const lib = require('crypto-js');
         const typed = require('crypto-js/lib-typedarrays');
         console.log(distinct(() => CryptoJS.lib.WordArray.random(16).toString()));
         console.log(distinct(() => lib.lib.WordArray.random(32).toString()));
         console.log(distinct(() => typed.random(8).toString()));"
    );
    assert_eq!(printed_by(&source).await, "20\n20\n20");
}

#[tokio::test]
async fn passphrase_salt_does_not_come_from_math_random() {
    let source = format!(
        "{STUBBED}
         const AES = require('crypto-js/aes');
         console.log(distinct(() => CryptoJS.AES.encrypt('same text', 'pw').toString()));
         console.log(distinct(() => AES.encrypt('same text', 'pw').salt.toString()));
         console.log(distinct(() => CryptoJS.TripleDES.encrypt('same text', 'pw').toString()));"
    );
    assert_eq!(printed_by(&source).await, "20\n20\n20");
}

#[tokio::test]
async fn iso10126_padding_does_not_come_from_math_random() {
    let source = format!(
        "{STUBBED}
         const key = CryptoJS.enc.Hex.parse('000102030405060708090a0b0c0d0e0f');
         const options = {{ iv: key, padding: CryptoJS.pad.Iso10126 }};
         console.log(distinct(() => CryptoJS.AES.encrypt('x', key, options).toString()));"
    );
    assert_eq!(printed_by(&source).await, "20");
}

#[tokio::test]
async fn data_encrypted_by_the_previous_version_still_decrypts() {
    // Made with the unchanged crypto-js 3.3.0.
    let source = "const utf8 = CryptoJS.enc.Utf8;
        const open = (cipher, data, secret, options) => CryptoJS[cipher].decrypt(data, secret, options).toString(utf8);
        console.log(open('AES', 'U2FsdGVkX18tPwhVRHJU2Hf5qpYm/I+++7f4GqSC1ANiJM70reLGwpB7BifCw3OS', 'pw1'));
        const key = CryptoJS.enc.Hex.parse('000102030405060708090a0b0c0d0e0f');
        const iv = CryptoJS.enc.Hex.parse('0f0e0d0c0b0a09080706050403020100');
        console.log(open('AES', 'fQ1FL1PyzoRt5yz9huc954o4+wDm2YPiAntUGQWWxwE=', key,
          { iv, padding: CryptoJS.pad.Iso10126 }));
        console.log(open('TripleDES', 'U2FsdGVkX19kqTF01F1hPXGN9oJfWp6L', 'pw2'));
        console.log(open('RC4', 'U2FsdGVkX19JJpCULtAvQdwYiBQnJw==', 'pw3'));
        console.log(open('Rabbit', 'U2FsdGVkX1/L8kAeVrK0QSJjcCptpw==', 'pw4'));";
    assert_eq!(
        printed_by(source).await,
        "old data, chữ Việt\npadded by the old version\nthree\nstream\nrabbit"
    );
}

#[tokio::test]
async fn random_keeps_the_sizes_scripts_rely_on() {
    let source = "const { random } = CryptoJS.lib.WordArray;
        for (const size of [0, 1, 5, 16, 33]) {
          const words = random(size);
          console.log(words.sigBytes, words.words.length, words.toString().length);
        }
        console.log(random().sigBytes, random(16).words.every((word) => Number.isInteger(word) && (word | 0) === word));
        console.log(new Set(random(4000).words).size > 990);";
    assert_eq!(
        printed_by(source).await,
        "0 0 0\n1 1 2\n5 2 10\n16 4 32\n33 9 66\n0 true\ntrue"
    );
}

#[tokio::test]
async fn an_absurd_size_is_an_error_of_the_script() {
    let (outcome, _) = run("CryptoJS.lib.WordArray.random(2 ** 40);").await;
    assert_ne!(error_of(&outcome), "");
}
