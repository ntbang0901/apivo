//! The one mail this server sends: a link to choose a new password.

use std::{collections::HashMap, fs, path::Path, sync::Mutex, sync::PoisonError, time::Duration};

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::{
        authentication::Credentials,
        client::{Certificate, Tls, TlsParameters},
        extension::ClientId,
    },
};
use openssl::x509::X509;

use crate::{
    clock::HOUR,
    config::{Mail, Security},
    door::error::Trouble,
};

const PER_HOUR: usize = 3;
const REMEMBERED: usize = 10_000;

pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    /// When each address was last asked for, within the past hour.
    asked: Mutex<HashMap<String, Vec<i64>>>,
}

impl Mailer {
    pub fn new(mail: &Mail) -> Result<Self, Trouble> {
        let wrong = |what: String| Trouble::invalid(format!("server.yaml: mail: {what}"));
        let host = mail.host.as_str();
        let mut transport = match mail.security {
            Security::Starttls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host),
            Security::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(host),
            Security::None => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
                host,
            )),
        }
        .map_err(|error| wrong(error.to_string()))?
        .port(mail.port)
        // Left to itself the library greets the mail server with this machine's name.
        .hello_name(ClientId::Domain("localhost".into()))
        .timeout(Some(Duration::from_secs(30)));
        if let Some(file) = &mail.ca
            && mail.security != Security::None
        {
            let trust = trusting(host, file).map_err(|error| wrong(format!("ca: {error}")))?;
            transport = transport.tls(match mail.security {
                Security::Tls => Tls::Wrapper(trust),
                _ => Tls::Required(trust),
            });
        }
        if let (Some(user), Some(file)) = (&mail.user, &mail.password_file) {
            let password = std::fs::read_to_string(file)
                .map_err(|error| wrong(format!("could not read passwordFile: {error}")))?;
            let password = password.trim_end_matches(['\r', '\n']).to_owned();
            transport = transport.credentials(Credentials::new(user.clone(), password));
        }
        Ok(Self {
            transport: transport.build(),
            from: mail
                .from
                .parse()
                .map_err(|_| wrong("from is not a mail address".into()))?,
            asked: Mutex::default(),
        })
    }

    /// Whether another mail may go to `address` now, counting this one.
    pub fn may_send(&self, address: &str, now: i64) -> bool {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if asked.len() >= REMEMBERED {
            asked.retain(|_, times| times.iter().any(|at| now - at < HOUR));
        }
        let times = asked.entry(address.into()).or_default();
        times.retain(|at| now - *at < HOUR);
        if times.len() >= PER_HOUR {
            return false;
        }
        times.push(now);
        true
    }

    pub async fn send(&self, to: &str, subject: &str, body: String) -> Result<(), String> {
        let to: Mailbox = to.parse().map_err(|_| "not a mail address".to_owned())?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|error| error.to_string())?;
        self.transport.send(message).await.map_err(|error| {
            let said = error.to_string();
            // The usual cause in a container, which lists no authorities at all.
            if said.contains("certificate") {
                format!(
                    "{said} Check which authorities this system lists, or name one in mail.ca \
                     (see the server guide)"
                )
            } else {
                said
            }
        })?;
        Ok(())
    }
}

/// The system's authorities and every certificate in `file`.
fn trusting(host: &str, file: &Path) -> Result<TlsParameters, String> {
    let pem = fs::read(file).map_err(|error| format!("could not read it: {error}"))?;
    let listed = X509::stack_from_pem(&pem).unwrap_or_default();
    if listed.is_empty() {
        return Err("it holds no PEM certificate".into());
    }
    let mut trust = TlsParameters::builder(host.to_owned());
    for one in listed {
        let der = one.to_der().map_err(|error| error.to_string())?;
        let one = Certificate::from_der(der).map_err(|error| error.to_string())?;
        trust = trust.add_root_certificate(one);
    }
    trust.build().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_ca_file_without_a_certificate_is_named_and_stops_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ca.pem");
        fs::write(&file, "not a certificate\n").unwrap();
        let mail = Mail {
            host: "smtp.example.test".into(),
            port: 587,
            security: Security::Starttls,
            user: None,
            password_file: None,
            from: "apivo <no-reply@example.test>".into(),
            ca: Some(file),
        };
        let error = Mailer::new(&mail).err().unwrap().to_string();
        assert!(error.contains("mail: ca"), "{error}");
    }
}
