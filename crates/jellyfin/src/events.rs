use super::{Client, Error, TIMEOUT};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Changes {
    pub items_added: Vec<String>,
    pub items_updated: Vec<String>,
    pub items_removed: Vec<String>,
}

pub struct Events(
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
);

impl Client {
    /// Subscribe with the signed-in user's session. Keep the token out of the URL.
    /// # Errors
    /// Fails if the socket cannot connect within the source timeout.
    pub async fn events(&self) -> Result<Events, Error> {
        if self.server.identity().await? != self.id {
            return Err(Error::Identity);
        }

        let mut url = self
            .server
            .base
            .join("socket")
            .map_err(|_| Error::Invalid)?;
        url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
            .map_err(|()| Error::Invalid)?;
        let mut request = url
            .as_str()
            .into_client_request()
            .map_err(|_| Error::Invalid)?;
        request.headers_mut().extend(self.headers.clone());
        let (socket, _) = tokio::time::timeout(TIMEOUT, connect_async(request))
            .await
            .map_err(|_| Error::Unavailable)?
            .map_err(|_| Error::Unavailable)?;
        Ok(Events(socket))
    }
}

impl Events {
    /// # Errors
    /// A closed or malformed stream needs reconnection and scoped recovery.
    pub async fn next_change(&mut self) -> Result<Changes, Error> {
        let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(20));
        heartbeat.tick().await;
        loop {
            let frame = tokio::select! {
                frame=self.0.next()=>frame.ok_or(Error::Unavailable)?,
                _=heartbeat.tick()=>{
                    self.keep_alive().await?;
                    continue;
                }
            };
            let frame = frame.map_err(|_| Error::Unavailable)?;
            if frame.is_close() {
                break;
            }
            if !frame.is_text() {
                continue;
            }
            let message: serde_json::Value =
                serde_json::from_slice(&frame.into_data()).map_err(|_| Error::Invalid)?;
            match message["MessageType"].as_str() {
                Some("LibraryChanged") => {
                    return serde_json::from_value(message["Data"].clone())
                        .map_err(|_| Error::Invalid);
                }
                Some("ForceKeepAlive" | "KeepAlive") => self.keep_alive().await?,
                _ => {}
            }
        }
        Err(Error::Unavailable)
    }

    async fn keep_alive(&mut self) -> Result<(), Error> {
        tokio::time::timeout(
            TIMEOUT,
            self.0.send(Message::text(r#"{"MessageType":"KeepAlive"}"#)),
        )
        .await
        .map_err(|_| Error::Unavailable)?
        .map_err(|_| Error::Unavailable)
    }
}
