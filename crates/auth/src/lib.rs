//! Signs requests for each kind of authentication.
//!
//! This crate sends nothing. The caller signs, sends, then asks whether to sign and send again.

mod asap;
mod aws_files;
mod aws_profile;
mod aws_signature;
mod aws_sso;
mod awsv4;
mod challenge;
mod crypto;
mod digest;
mod edgegrid;
mod hawk;
mod js_json;
mod jwt;
mod keys;
mod md4;
mod ntlm;
mod ntlm_message;
mod oauth1;
mod params;
mod query;
mod simple;
mod time;

use std::{fmt, time::SystemTime};

use s1post_core::{Auth, Request, Response};

pub use aws_profile::{AwsLogin, AwsProfile, AwsProfileInfo, list_aws_profiles, load_aws_profile};
pub use aws_sso::AwsSso;
pub use digest::DigestMemory;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("unsupported auth type: {0}")]
    Unsupported(String),
    #[error("missing {0}")]
    Missing(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("could not read the body to sign it: {0}")]
    Body(#[from] std::io::Error),
}

/// Source of time and random numbers. Tests pass fixed values to compare signatures with the documents.
pub struct SignContext<'a> {
    pub now: SystemTime,
    /// Returns a string of letters and digits of the requested length.
    pub nonce: &'a (dyn Fn(usize) -> String + Sync),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// This response is the final result.
    Done,
    /// Sign the original request again and send once more.
    Resend,
}

/// Holds the state of one authentication, such as the challenge of Digest and NTLM.
pub struct Signer {
    auth: Auth,
    method: Method,
}

enum Method {
    None,
    /// Types that remember nothing between sends.
    Once(fn(&Auth, &mut Request, &SignContext<'_>) -> Result<(), AuthError>),
    Digest(digest::Session),
    Ntlm(ntlm::Handshake),
}

impl Signer {
    /// `noauth` and an empty type give a signer that does nothing.
    pub fn new(auth: &Auth) -> Result<Self, AuthError> {
        let method = match auth.kind.as_str() {
            "" | "noauth" => Method::None,
            "basic" => Method::Once(simple::basic),
            "bearer" => Method::Once(simple::bearer),
            "apikey" => Method::Once(simple::apikey),
            "oauth2" => Method::Once(simple::oauth2),
            "jwt" => Method::Once(jwt::sign),
            "asap" => Method::Once(asap::sign),
            "hawk" => Method::Once(hawk::sign),
            "oauth1" => Method::Once(oauth1::sign),
            "awsv4" => Method::Once(awsv4::sign),
            "edgegrid" => Method::Once(edgegrid::sign),
            "digest" => Method::Digest(digest::Session::default()),
            "ntlm" => Method::Ntlm(ntlm::Handshake::default()),
            other => return Err(AuthError::Unsupported(other.to_string())),
        };
        Ok(Self {
            auth: auth.clone(),
            method,
        })
    }

    /// Signs on with the nonce received by other requests sharing `memory`. Types other than Digest have
    /// nothing to remember.
    pub fn sharing(mut self, memory: &DigestMemory) -> Self {
        if let Method::Digest(session) = &mut self.method {
            session.memory = memory.clone();
        }
        self
    }

    /// From here on, the part shared with other requests is neither read nor written.
    pub fn stop_sharing(&mut self) {
        if let Method::Digest(session) = &mut self.method {
            session.memory = DigestMemory::default();
        }
    }

    /// The last send carried a signature made from a challenge. If that hop was accepted and the redirect target
    /// still answers 401, signing again does not help.
    pub fn has_answered(&self) -> bool {
        match &self.method {
            Method::None | Method::Once(_) => false,
            Method::Digest(session) => session.has_signed(),
            Method::Ntlm(handshake) => matches!(handshake, ntlm::Handshake::Authenticate(_)),
        }
    }

    /// Adds the signature to the request. Each resend must call it on a fresh copy of the original.
    ///
    /// On error the request stays as it was, so it can still be sent.
    pub fn sign(
        &mut self,
        request: &mut Request,
        context: &SignContext<'_>,
    ) -> Result<(), AuthError> {
        match &mut self.method {
            Method::None => Ok(()),
            Method::Once(sign) => sign(&self.auth, request, context),
            Method::Digest(session) => session.sign(&self.auth, request, context),
            Method::Ntlm(handshake) => handshake.sign(&self.auth, request, context),
        }
    }

    /// Looks at the response to know whether to sign again. The caller limits the number of resends.
    pub fn review(
        &mut self,
        _request: &Request,
        response: &Response,
    ) -> Result<Verdict, AuthError> {
        // 403 is treated like 401 because some servers send 403 with a challenge.
        if !matches!(response.status, 401 | 403) || self.auth.flag("disableRetryRequest") {
            return Ok(Verdict::Done);
        }
        match &mut self.method {
            Method::None | Method::Once(_) => Ok(Verdict::Done),
            Method::Digest(session) => session.review(&self.auth, response),
            Method::Ntlm(handshake) => handshake.review(&self.auth, response),
        }
    }

    /// Sends of this signer must go over the same connection (NTLM).
    pub fn needs_pinned_connection(&self) -> bool {
        matches!(self.method, Method::Ntlm(_))
    }
}

/// Prints only the type name, because the parameters hold passwords and keys.
impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signer")
            .field("kind", &self.auth.kind)
            .finish_non_exhaustive()
    }
}
