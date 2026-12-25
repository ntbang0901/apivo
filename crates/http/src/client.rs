use std::sync::Arc;

use s1post_core::{CookieStore, Exchange, Request};

use crate::{
    ClientConfig, HttpError, ResolveOverride, SendError, SendOptions, hop, pool::Pool,
    proxy::Chooser, redirect, tls::Tls, trace::Trace,
};

/// Dùng chung được giữa nhiều luồng; bản `clone` dùng chung kết nối.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub cookies: Option<Arc<dyn CookieStore>>,
    pub resolve: Vec<ResolveOverride>,
    pub proxies: Chooser,
    pub tls: Arc<Tls>,
    pub pool: Pool,
}

impl Client {
    /// Báo lỗi ngay khi file chứng chỉ không đọc được, thay vì đợi tới lúc gửi.
    pub fn new(config: ClientConfig) -> Result<Self, HttpError> {
        let inner = Inner {
            tls: Arc::new(Tls::new(&config)?),
            proxies: Chooser::new(&config.proxy),
            cookies: config.cookies,
            resolve: config.resolve,
            pool: Pool::default(),
        };
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Gửi một request và theo redirect. Hủy bằng cách bỏ future này.
    ///
    /// Header đi ra đúng thứ tự và chữ hoa thường như trong `request`. Client chỉ tự thêm
    /// `Host`, `Content-Length` hoặc `Transfer-Encoding` khi chúng chưa có, và nối cookie trong
    /// kho vào sau header `Cookie` đã gõ.
    pub async fn send(
        &self,
        request: Request,
        options: &SendOptions,
    ) -> Result<Exchange, Box<SendError>> {
        let trace = Trace::default();
        let sending = self.follow(request, options, &trace);
        let result = match options.timeout {
            None => sending.await,
            Some(limit) => tokio::time::timeout(limit, sending)
                .await
                .unwrap_or(Err(HttpError::Timeout { limit })),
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
        loop {
            let hop = hop::run(&self.inner, &request, options, &order, trace).await?;
            let Some(hop) = hop.filter(|_| options.follow_redirects) else {
                return Ok(());
            };
            let Some(next) = redirect::next(&request, &hop, options)? else {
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
            (request, order) = (next.request, next.order);
        }
    }
}
