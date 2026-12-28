use super::{Blocker, Error, Value, template};
use crabber_http::{
    Client,
    header::{self, HeaderMap, HeaderValue},
};
use tokio::sync::Mutex;

#[derive(Default)]
pub struct Credentials {
    pub key: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub cookie: Option<String>,
}

#[derive(Clone)]
pub(super) enum Login {
    Public,
    Cookie,
    Api(&'static str, &'static str),
    Form(String, Vec<(String, String)>),
}

impl Login {
    pub fn parse(def: &Value) -> Result<Self, Blocker> {
        let spec = &def["login"];
        if spec.is_null() && def["type"] == "public" {
            return Ok(Self::Public);
        }
        if !spec["captcha"].is_null()
            || !spec["selectorinputs"].is_null()
            || !spec["getselectorinputs"].is_null()
        {
            return Err(Blocker::Authentication);
        }
        match spec["method"].as_str() {
            Some("cookie") => Ok(Self::Cookie),
            Some("get") => {
                for (key, value) in def["search"]["headers"].as_mapping().into_iter().flatten() {
                    let Some(name) = key.as_str() else { continue };
                    let Some(pattern) = value[0].as_str().or_else(|| value.as_str()) else {
                        continue;
                    };
                    match (name.to_ascii_lowercase().as_str(), pattern) {
                        ("x-api-key", "{{ .Config.apikey }}") => {
                            return Ok(Self::Api("x-api-key", ""));
                        }
                        ("authorization", "Bearer {{ .Config.apikey }}") => {
                            return Ok(Self::Api("authorization", "Bearer "));
                        }
                        _ => {}
                    }
                }
                Err(Blocker::Authentication)
            }
            Some("post" | "form") => {
                let path = spec["submitpath"]
                    .as_str()
                    .or_else(|| spec["path"].as_str())
                    .ok_or(Blocker::Authentication)?;
                if path.contains("{{") {
                    return Err(Blocker::Authentication);
                }
                let mut fields = Vec::new();
                for (key, value) in spec["inputs"].as_mapping().ok_or(Blocker::Authentication)? {
                    let text = template::scalar(value).ok_or(Blocker::Authentication)?;
                    if text.contains("{{")
                        && !matches!(
                            text.as_str(),
                            "{{ .Config.username }}" | "{{ .Config.password }}"
                        )
                    {
                        return Err(Blocker::Authentication);
                    }
                    fields.push((
                        key.as_str().ok_or(Blocker::Authentication)?.to_owned(),
                        text,
                    ));
                }
                for name in ["{{ .Config.username }}", "{{ .Config.password }}"] {
                    if !fields.iter().any(|(_, v)| v == name) {
                        return Err(Blocker::Authentication);
                    }
                }
                Ok(Self::Form(path.to_owned(), fields))
            }
            _ => Err(Blocker::Authentication),
        }
    }
}

fn secret(value: &str) -> Result<HeaderValue, Error> {
    if value.trim().is_empty() {
        return Err(Error::Credentials);
    }
    let mut header = HeaderValue::from_str(value).map_err(|_| Error::Credentials)?;
    header.set_sensitive(true);
    Ok(header)
}

pub(super) struct Session {
    initial: HeaderMap,
    form: Option<(String, Vec<(String, String)>)>,
    current: Mutex<Option<HeaderMap>>,
}

impl Session {
    pub fn new(login: Login, credentials: Credentials) -> Result<Self, Error> {
        let mut initial = HeaderMap::new();
        let mut form = None;
        match login {
            Login::Public => {}
            Login::Cookie => {
                let value = credentials.cookie.ok_or(Error::Credentials)?;
                if !value.contains('=') {
                    return Err(Error::Credentials);
                }
                initial.insert(header::COOKIE, secret(&value)?);
            }
            Login::Api(name, prefix) => {
                let key = credentials
                    .key
                    .filter(|k| !k.is_empty())
                    .ok_or(Error::Credentials)?;
                initial.insert(name, secret(&format!("{prefix}{key}"))?);
            }
            Login::Form(path, mut fields) => {
                for (_, v) in &mut fields {
                    let input = match v.as_str() {
                        "{{ .Config.username }}" => credentials.username.as_ref(),
                        "{{ .Config.password }}" => credentials.password.as_ref(),
                        _ => continue,
                    };
                    v.clone_from(input.filter(|s| !s.is_empty()).ok_or(Error::Credentials)?);
                }
                form = Some((path, fields));
            }
        }
        Ok(Self {
            initial,
            form,
            current: Mutex::new(None),
        })
    }

    pub async fn headers(&self, http: &Client) -> Result<HeaderMap, Error> {
        let mut current = self.current.lock().await;
        if let Some(headers) = current.as_ref() {
            return Ok(headers.clone());
        }
        let mut headers = self.initial.clone();
        if let Some((path, fields)) = &self.form {
            let reply = http
                .login_form(path, fields)
                .await
                .map_err(|error| map_http(&error))?;
            let cookies = reply
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|v| v.to_str().ok()?.split(';').next())
                .filter(|s| s.contains('='))
                .collect::<Vec<_>>()
                .join("; ");
            headers.insert(header::COOKIE, secret(&cookies)?);
        }
        *current = Some(headers.clone());
        Ok(headers)
    }

    pub async fn solved(
        &self,
        http: &Client,
        solver: &Client,
        url: &str,
    ) -> Result<Vec<u8>, Error> {
        use serde_json::json;
        let mut headers = self.headers(http).await?;
        let mut cookies = std::collections::BTreeMap::new();
        if let Some(value) = headers.get(header::COOKIE) {
            for pair in value.to_str().map_err(|_| Error::Credentials)?.split(';') {
                let (name, value) = pair.trim().split_once('=').ok_or(Error::Credentials)?;
                cookies.insert(name.to_owned(), value.to_owned());
            }
        }
        let input: Vec<_> = cookies
            .iter()
            .map(|(name, value)| json!({"name":name,"value":value}))
            .collect();
        let reply: serde_json::Value = solver
            .post_json(
                "v1",
                &json!({"cmd":"request.get","url":url,"cookies":input,"maxTimeout":70_000}),
            )
            .await
            .map_err(|error| map_http(&error))?;
        let solution = &reply["solution"];
        let origin = url::Url::parse(url).map_err(|_| Error::Invalid)?;
        if solution["status"] != 200
            || solution["url"].as_str().is_some_and(|s| {
                !url::Url::parse(s).is_ok_and(|final_url| final_url.origin() == origin.origin())
            })
        {
            return Err(Error::Unavailable);
        }
        for item in solution["cookies"].as_array().into_iter().flatten() {
            if let (Some(k), Some(v)) = (item["name"].as_str(), item["value"].as_str())
                && !k.contains([';', '='])
                && !v.contains(';')
            {
                cookies.insert(k.to_owned(), v.to_owned());
            }
        }
        if !cookies.is_empty() {
            let cookie = cookies
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            headers.insert(header::COOKIE, secret(&cookie)?);
        }
        if let Some(agent) = solution["userAgent"].as_str() {
            headers.insert(header::USER_AGENT, secret(agent)?);
        }
        *self.current.lock().await = Some(headers);
        let html = solution["response"]
            .as_str()
            .filter(|s| s.len() <= 8 << 20)
            .ok_or(Error::Invalid)?;
        Ok(html.as_bytes().to_vec())
    }

    pub async fn get(&self, http: &Client, path: &str, limit: usize) -> Result<Vec<u8>, Error> {
        let request = || async {
            let headers = self.headers(http).await?;
            http.get_with_headers(path, &(), headers, limit)
                .await
                .map_err(|error| map_http(&error))
        };
        match request().await {
            Err(Error::Credentials) if self.form.is_some() => {
                *self.current.lock().await = None;
                request().await
            }
            result => result,
        }
    }
}

fn map_http(error: &crabber_http::Error) -> Error {
    match error {
        crabber_http::Error::Status { status, .. } if matches!(status.as_u16(), 401 | 403) => {
            Error::Credentials
        }
        _ => Error::Unavailable,
    }
}
