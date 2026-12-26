use reqwest::{RequestBuilder, header, multipart};
use serde::Serialize;

use super::{Client, Error, bounded};

/// Keep the HTTP status so callers can distinguish accepted and completed work.
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Client {
    /// Post JSON with scoped headers, including endpoints with empty responses.
    ///
    /// # Errors
    /// Returns encoding, transport, status or response size errors.
    pub async fn post_document(
        &self,
        path: &str,
        body: &impl Serialize,
        headers: header::HeaderMap,
        limit: usize,
    ) -> Result<Reply, Error> {
        let builder = self.0.http.post(self.url(path)?).json(body);
        self.submit(builder, headers, limit).await
    }

    /// Submit URL-encoded fields once. A lost response must not replay a mutation.
    ///
    /// # Errors
    /// Returns encoding, transport, HTTP status or response size errors.
    pub async fn post_form(
        &self,
        path: &str,
        fields: &impl Serialize,
        headers: header::HeaderMap,
        limit: usize,
    ) -> Result<Reply, Error> {
        let builder = self.0.http.post(self.url(path)?).form(fields);
        self.submit(builder, headers, limit).await
    }

    /// Upload one file as multipart form data, without retries.
    ///
    /// # Errors
    /// Returns transport, HTTP status or response size errors.
    pub async fn upload(
        &self,
        path: &str,
        field: &'static str,
        filename: &'static str,
        data: Vec<u8>,
        headers: header::HeaderMap,
        limit: usize,
    ) -> Result<Reply, Error> {
        let part = multipart::Part::bytes(data).file_name(filename);
        let form = multipart::Form::new().part(field, part);
        let builder = self.0.http.post(self.url(path)?).multipart(form);
        self.submit(builder, headers, limit).await
    }

    /// Upload one file alongside text fields without putting credentials in the URL.
    ///
    /// # Errors
    /// Reports invalid paths, transport errors or an oversized response.
    pub async fn upload_form(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        field: &'static str,
        filename: String,
        data: Vec<u8>,
        limit: usize,
    ) -> Result<Reply, Error> {
        let part = multipart::Part::bytes(data).file_name(filename);
        let mut form = multipart::Form::new().part(field, part);
        for &(name, value) in fields {
            form = form.text(name.to_owned(), value.to_owned());
        }
        let builder = self.0.http.post(self.url(path)?).multipart(form);
        self.submit(builder, header::HeaderMap::new(), limit).await
    }

    async fn submit(
        &self,
        builder: RequestBuilder,
        headers: header::HeaderMap,
        limit: usize,
    ) -> Result<Reply, Error> {
        let request = builder
            .headers(headers)
            .header(header::ORIGIN, self.0.base.origin().ascii_serialization())
            .build()?;

        self.send(
            request,
            super::ResponsePolicy::Success,
            |response| async move {
                Ok(Reply {
                    status: response.status().as_u16(),
                    body: bounded(response, limit).await?,
                })
            },
        )
        .await
    }
}
