//! The one mail this server sends: a link to choose a new password.

use std::{collections::HashMap, sync::Mutex, sync::PoisonError, time::Duration};

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::{authentication::Credentials, extension::ClientId},
};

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
        self.transport
            .send(message)
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}
