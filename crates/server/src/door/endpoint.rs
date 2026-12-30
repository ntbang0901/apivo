//! Three ways to build a route, one for each kind of key.

use std::sync::Arc;

use apivo_access::{Act, Caller, Need, Pass};
use axum::{extract::Request, http::Method, response::Response};
use futures_util::future::BoxFuture;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, de::DeserializeOwned};

use super::{Call, Target, body::json, body::params, error::Trouble, gate::gate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// No key, with the reason.
    Open(&'static str),
    /// Any valid key is enough: it only touches the caller's own things.
    Session,
    Key(Act, Target),
}

type Work = BoxFuture<'static, Result<Response, Trouble>>;
type Run = Arc<dyn Fn(Call, Option<Caller>, Request) -> Work + Send + Sync>;

/// Request and response types, for OpenAPI.
#[derive(Clone, Copy)]
pub struct Shape {
    pub takes_inline: fn(&mut SchemaGenerator) -> Schema,
    pub takes: fn(&mut SchemaGenerator) -> Schema,
    pub gives: fn(&mut SchemaGenerator) -> Schema,
}

impl Shape {
    fn of<P: JsonSchema, R: JsonSchema>() -> Self {
        Self {
            takes_inline: P::json_schema,
            takes: SchemaGenerator::subschema_for::<P>,
            gives: SchemaGenerator::subschema_for::<R>,
        }
    }
}

pub struct Endpoint {
    pub method: Method,
    pub path: &'static str,
    pub door: Door,
    pub says: &'static str,
    /// Empty on routes that take or return raw content.
    pub shape: Option<Shape>,
    /// Query of a raw route, only used to describe it in OpenAPI.
    pub(super) query: Option<fn(&mut SchemaGenerator) -> Schema>,
    pub(super) run: Run,
}

impl Endpoint {
    /// Tells OpenAPI what this raw route reads from the query.
    pub fn reading_query<P: JsonSchema>(mut self) -> Self {
        self.query = Some(P::json_schema);
        self
    }

    pub fn open<P, R, F, W>(
        method: Method,
        path: &'static str,
        why: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                let params = params(&call, request).await?;
                Ok(json(&work(call, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Open(why),
            says,
            shape: Some(Shape::of::<P, R>()),
            query: None,
            run,
        }
    }

    pub fn session<P, R, F, W>(
        method: Method,
        path: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, Caller, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, who, request| {
            let work = work.clone();
            Box::pin(async move {
                let who = who.ok_or_else(Trouble::unauthorized)?;
                let params = params(&call, request).await?;
                Ok(json(&work(call, who, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Session,
            says,
            shape: Some(Shape::of::<P, R>()),
            query: None,
            run,
        }
    }

    pub fn key<N, P, R, F, W>(
        method: Method,
        path: &'static str,
        target: Target,
        says: &'static str,
        work: F,
    ) -> Self
    where
        N: Need + Sync,
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, Pass<N>, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                // Ask for the key before reading the body: a stranger cannot make the server read 8
                // MB.
                let pass = gate::<N>(&call).await?;
                let params = params(&call, request).await?;
                Ok(json(&work(call, pass, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Key(N::ACT, target),
            says,
            shape: Some(Shape::of::<P, R>()),
            query: None,
            run,
        }
    }

    /// A route that takes or returns raw content, still declaring its key as usual.
    pub fn raw<N, F, W>(
        method: Method,
        path: &'static str,
        target: Target,
        says: &'static str,
        work: F,
    ) -> Self
    where
        N: Need + Sync,
        F: Fn(Call, Pass<N>, Request) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<Response, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                let pass = gate::<N>(&call).await?;
                work(call, pass, request).await
            })
        });
        Self {
            method,
            path,
            door: Door::Key(N::ACT, target),
            says,
            shape: None,
            query: None,
            run,
        }
    }

    /// A route without a key that reads and writes raw content.
    pub fn raw_open<F, W>(
        method: Method,
        path: &'static str,
        why: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        F: Fn(Call, Request) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<Response, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| Box::pin(work.clone()(call, request)));
        Self {
            method,
            path,
            door: Door::Open(why),
            says,
            shape: None,
            query: None,
            run,
        }
    }
}
