use super::{Client, Error, TIMEOUT};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::collections::BTreeSet;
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
    #[serde(skip)]
    pub playback_changed: Vec<String>,
}

pub struct Events {
    socket: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    active: BTreeSet<String>,
}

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
        let (mut socket, _) = tokio::time::timeout(TIMEOUT, connect_async(request))
            .await
            .map_err(|_| Error::Unavailable)?
            .map_err(|_| Error::Unavailable)?;
        tokio::time::timeout(
            TIMEOUT,
            socket.send(Message::text(
                r#"{"MessageType":"SessionsStart","Data":"0,1500"}"#,
            )),
        )
        .await
        .map_err(|_| Error::Unavailable)?
        .map_err(|_| Error::Unavailable)?;
        Ok(Events {
            socket,
            active: BTreeSet::new(),
        })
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
                frame=self.socket.next()=>frame.ok_or(Error::Unavailable)?,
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
                Some("Sessions" | "UserDataChanged") => {
                    let ids = self.playback(&message);
                    if !ids.is_empty() {
                        return Ok(Changes {
                            playback_changed: ids,
                            ..Default::default()
                        });
                    }
                }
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

    // These are wakeups only. Always read history and active sessions over HTTP.
    fn playback(&mut self, message: &serde_json::Value) -> Vec<String> {
        let data = &message["Data"];
        if let Some(sessions) = data.as_array() {
            let active = sessions
                .iter()
                .filter_map(|s| s["NowPlayingItem"]["Id"].as_str().map(str::to_owned))
                .collect();
            let stopped = self.active.difference(&active).cloned().collect();
            self.active = active;
            return stopped;
        }
        data["UserDataList"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|u| u["ItemId"].as_str().map(str::to_owned))
            .collect()
    }

    async fn keep_alive(&mut self) -> Result<(), Error> {
        tokio::time::timeout(
            TIMEOUT,
            self.socket
                .send(Message::text(r#"{"MessageType":"KeepAlive"}"#)),
        )
        .await
        .map_err(|_| Error::Unavailable)?
        .map_err(|_| Error::Unavailable)
    }
}
