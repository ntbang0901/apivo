use std::{pin::pin, sync::Arc, time::Duration};

use s1post_core::{CookieStore, Exchange, Request};

use crate::{
    ClientConfig, HttpError, ResolveOverride, SendError, SendOptions, hop, pool::Pool,
    proxy::Chooser, redirect, tls::Tls, trace::Trace,
};

/// Safe to share between threads; a `clone` shares the connections.
#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub cookies: Option<Arc<dyn CookieStore>>,
    pub resolve: Vec<ResolveOverride>,
    pub proxies: Arc<Chooser>,
    pub tls: Arc<Tls>,
    pub pool: Pool,
}

impl Client {
    /// Fails right away when a certificate file cannot be read, instead of at send time.
    pub fn new(config: ClientConfig) -> Result<Self, HttpError> {
        let inner = Inner {
            tls: Arc::new(Tls::new(&config)?),
            proxies: Arc::new(Chooser::new(&config.proxy)),
            cookies: config.cookies,
            resolve: config.resolve,
            pool: Pool::default(),
        };
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// An identical client with its own cookie jar and connections.
    #[must_use]
    pub fn with_cookies(&self, cookies: Arc<dyn CookieStore>) -> Self {
        let Inner {
            resolve,
            proxies,
            tls,
            ..
        } = &*self.inner;
        Self {
            inner: Arc::new(Inner {
                cookies: Some(cookies),
                resolve: resolve.clone(),
                proxies: proxies.clone(),
                tls: tls.clone(),
                pool: Pool::default(),
            }),
        }
    }

    /// Sends one request and follows redirects. Cancel by dropping the future.
    ///
    /// Headers go out in the order and letter case found in `request`. The client only adds `Host`,
    /// `Content-Length` or `Transfer-Encoding` when they are missing, and appends the jar's cookies
    /// after the `Cookie` header that was typed.
    pub async fn send(
        &self,
        mut request: Request,
        options: &SendOptions,
    ) -> Result<Exchange, Box<SendError>> {
        if let Some(upgrade) = &options.upgrade {
            upgrade.prepare(&mut request);
        }
        let cookies = self.inner.cookies.clone().filter(|_| options.use_cookies);
        let trace = Trace::new(cookies).watched_by(options.observer.clone());
        let sending = self.follow(request, options, &trace);
        let sending = async {
            match options.timeout {
                None => sending.await,
                Some(limit) => unless_silent(limit, &trace, sending).await,
            }
        };
        let result = match &options.halt {
            None => sending.await,
            Some(halt) => tokio::select! {
                // Everything had already arrived when stop was pressed, so it is still complete.
                biased;
                result = sending => result,
                () = halt.stopped() => Err(HttpError::Stopped),
            },
        };
        let hops = trace.into_hops();
        let error = match result {
            Err(error) => error,
            Ok(()) => match Exchange::new(hops) {
                Some(exchange) => return Ok(exchange),
                None => {
                    let (error, hops) = (HttpError::Closed, vec![]);
                    return Err(Box::new(SendError { error, hops }));
                }
            },
        };
        Err(Box::new(SendError { error, hops }))
    }

    async fn follow(
        &self,
        mut request: Request,
        options: &SendOptions,
        trace: &Trace,
    ) -> Result<(), HttpError> {
        let mut followed = 0;
        let mut order = options.header_order.clone();
        pass(options, &mut request, false, trace)?;
        loop {
            let hop = hop::run(&self.inner, &request, options, &order, trace).await?;
            let Some(hop) = hop.filter(|_| options.follow_redirects) else {
                return Ok(());
            };
            let Some(mut next) = redirect::next(&request, &hop, options)? else {
                return Ok(());
            };
            if followed == options.max_redirects {
                return Err(HttpError::TooManyRedirects {
                    max: options.max_redirects,
                });
            }
            followed += 1;
            if let Some(warning) = next.warning {
                trace.warn(warning);
            }
            pass(options, &mut next.request, true, trace)?;
            (request, order) = (next.request, next.order);
        }
    }
}

pub(crate) fn pass(
    options: &SendOptions,
    request: &mut Request,
    redirected: bool,
    trace: &Trace,
) -> Result<(), HttpError> {
    let Some(guard) = &options.guard else {
        return Ok(());
    };
    let note = guard
        .check(request, redirected)
        .map_err(HttpError::Barred)?;
    if let Some(note) = note {
        trace.warn(note);
    }
    Ok(())
}

/// Gives up when nothing progresses for `limit`. A long download is fine while data keeps arriving.
async fn unless_silent(
    limit: Duration,
    trace: &Trace,
    sending: impl Future<Output = Result<(), HttpError>>,
) -> Result<(), HttpError> {
    let mut sending = pin!(sending);
    loop {
        let Some(deadline) = trace.last_active().checked_add(limit) else {
            return sending.await;
        };
        if let Ok(result) = tokio::time::timeout_at(deadline.into(), sending.as_mut()).await {
            return result;
        }
        if trace.last_active().elapsed() >= limit {
            let connecting = trace.is_connecting();
            return Err(HttpError::Timeout { limit, connecting });
        }
    }
}
