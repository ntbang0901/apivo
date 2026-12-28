//! Passwords: the policy and scrypt hashing. One hash takes 32 MB, so at most two run at once.

use std::sync::OnceLock;

use icu_normalizer::ComposingNormalizerBorrowed;
use openssl::{base64, memcmp, pkcs5::scrypt};
use tokio::sync::Semaphore;

use crate::{door::error::Trouble, random};

const LOG_N: u32 = 15;
const R: u64 = 8;
const P: u64 = 3;
const LENGTH: usize = 32;
const SHORTEST: usize = 12;
const LONGEST: usize = 1024;
const AT_ONCE: usize = 2;

/// `field` is the name of the input this password was typed into.
pub fn check_policy(field: &str, password: &str, login: &str) -> Result<(), Trouble> {
    let length = normal(password).chars().count();
    if length < SHORTEST {
        return Err(Trouble::invalid_field(
            field,
            "the password needs at least 12 characters",
        ));
    }
    if length > LONGEST {
        return Err(Trouble::invalid_field(field, "the password is too long"));
    }
    if super::normal_login(password) == super::normal_login(login) {
        return Err(Trouble::invalid_field(
            field,
            "the password must differ from the login name",
        ));
    }
    Ok(())
}

/// The same accented text typed two different ways has to give the same string.
pub(super) fn normal(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfkc()
        .normalize(text)
        .into_owned()
}

fn derive(password: &str, salt: &[u8], log_n: u32, r: u64, p: u64) -> Result<Vec<u8>, Trouble> {
    let mut out = vec![0; LENGTH];
    let n = 1u64.checked_shl(log_n).unwrap_or_default();
    let memory = 128 * n * r * 2 + 1024 * 1024;
    scrypt(normal(password).as_bytes(), salt, n, r, p, memory, &mut out)?;
    Ok(out)
}

fn hash_now(password: &str) -> Result<String, Trouble> {
    let salt = random::bytes::<16>()?;
    let hash = derive(password, &salt, LOG_N, R, P)?;
    Ok(format!(
        "$scrypt$ln={LOG_N},r={R},p={P}${}${}",
        base64::encode_block(&salt),
        base64::encode_block(&hash)
    ))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    Wrong,
    Right,
    /// Correct, but hashed with old parameters, so it should be hashed again.
    Stale,
}

fn verify_now(password: &str, phc: &str) -> Result<Checked, Trouble> {
    let broken = || Trouble::Internal("the stored password is corrupted".into());
    let mut parts = phc.split('$').skip(1);
    let (Some("scrypt"), Some(params), Some(salt), Some(hash)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(broken());
    };
    let mut number = params
        .split(',')
        .filter_map(|one| one.split_once('=')?.1.parse::<u64>().ok());
    let (Some(log_n), Some(r), Some(p)) = (number.next(), number.next(), number.next()) else {
        return Err(broken());
    };
    let salt = base64::decode_block(salt).map_err(|_| broken())?;
    let hash = base64::decode_block(hash).map_err(|_| broken())?;
    let found = derive(password, &salt, log_n as u32, r, p)?;
    let same = found.len() == hash.len() && memcmp::eq(&found, &hash);
    Ok(match same {
        false => Checked::Wrong,
        true if (log_n, r, p) == (u64::from(LOG_N), R, P) => Checked::Right,
        true => Checked::Stale,
    })
}

async fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    static TURNS: Semaphore = Semaphore::const_new(AT_ONCE);
    let _turn = TURNS.acquire().await.map_err(|_| Trouble::busy())?;
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| Err(Trouble::Internal("hashing the password panicked".into())))
}

pub async fn hash(password: String) -> Result<String, Trouble> {
    off_thread(move || hash_now(&password)).await
}

/// An empty `phc` means the account does not exist: hash once anyway, so response time does not
/// give that away.
pub async fn verify(password: String, phc: Option<String>) -> Result<Checked, Trouble> {
    off_thread(move || match phc {
        Some(phc) => verify_now(&password, &phc),
        None => {
            static NOBODY: OnceLock<String> = OnceLock::new();
            let decoy = match NOBODY.get() {
                Some(decoy) => decoy,
                None => {
                    let fresh = hash_now(&random::hex_id::<16>()?)?;
                    NOBODY.get_or_init(|| fresh)
                }
            };
            verify_now(&password, decoy)?;
            Ok(Checked::Wrong)
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_password_is_checked_the_same_however_its_marks_were_typed() {
        let composed = "Mật khẩu của Linh 🚀";
        let phc = hash(composed.into()).await.unwrap();
        assert!(phc.starts_with("$scrypt$ln=15,r=8,p=3$"), "{phc}");
        let decomposed = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd()
            .normalize(composed)
            .into_owned();
        assert_ne!(composed, decomposed);
        let right = verify(decomposed, Some(phc.clone())).await.unwrap();
        assert_eq!(right, Checked::Right);
        let wrong = verify("Mật khẩu khác hẳn".into(), Some(phc)).await.unwrap();
        assert_eq!(wrong, Checked::Wrong);
        let nobody = verify(composed.into(), None).await.unwrap();
        assert_eq!(nobody, Checked::Wrong);
    }

    #[tokio::test]
    async fn a_password_hashed_with_older_settings_still_opens_and_asks_for_a_new_one() {
        let salt = [7u8; 16];
        let old = derive("mật khẩu cũ rích", &salt, 14, 8, 1).unwrap();
        let phc = format!(
            "$scrypt$ln=14,r=8,p=1${}${}",
            base64::encode_block(&salt),
            base64::encode_block(&old)
        );
        let checked = verify("mật khẩu cũ rích".into(), Some(phc)).await.unwrap();
        assert_eq!(checked, Checked::Stale);
    }

    #[test]
    fn a_short_password_or_the_login_itself_is_refused() {
        assert!(check_policy("password", "ngắn quá", "linh").is_err());
        assert!(check_policy("password", "Nguyen.Van.Linh", "nguyen.van.linh").is_err());
        check_policy("password", "chữ thường là đủ", "linh").unwrap();
    }
}
