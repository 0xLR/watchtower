use crate::{password_digest, ptz::PtzError, xml};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::time::Duration;

pub(crate) struct SoapClient {
    client: reqwest::Client,
    username: String,
    password: Option<String>,
}
impl SoapClient {
    pub fn new(_host: &str, username: &str, password: Option<&str>) -> Result<Self, PtzError> {
        Ok(Self {
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(3))
                .build()
                .map_err(|_| PtzError::Connection)?,
            username: username.into(),
            password: password.map(str::to_owned),
        })
    }
    pub async fn call(
        &self,
        endpoint: &reqwest::Url,
        namespace: &str,
        operation: &str,
        inner: &str,
    ) -> Result<String, PtzError> {
        let created = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| PtzError::Connection)?;
        let nonce = uuid::Uuid::new_v4();
        let digest = password_digest(
            nonce.as_bytes(),
            &created,
            self.password.as_deref().unwrap_or(""),
        );
        let security = if self.username.is_empty() {
            String::new()
        } else {
            format!(
                r#"<s:Header><wsse:Security s:mustUnderstand="1" xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd" xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"><wsse:UsernameToken><wsse:Username>{}</wsse:Username><wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{digest}</wsse:Password><wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</wsse:Nonce><wsu:Created>{created}</wsu:Created></wsse:UsernameToken></wsse:Security></s:Header>"#,
                xml(&self.username),
                STANDARD.encode(nonce.as_bytes())
            )
        };
        let body = format!(
            r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:p="{namespace}" xmlns:tt="http://www.onvif.org/ver10/schema">{security}<s:Body><p:{operation}>{inner}</p:{operation}></s:Body></s:Envelope>"#
        );
        let mut response = self
            .client
            .post(endpoint.clone())
            .header(
                "content-type",
                format!("application/soap+xml; charset=utf-8; action=\"{namespace}/{operation}\""),
            )
            .body(body)
            .send()
            .await
            .map_err(|_| PtzError::Connection)?;
        if matches!(response.status().as_u16(), 401 | 403) {
            return Err(PtzError::Authentication);
        }
        let status = response.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| PtzError::Connection)? {
            if bytes.len() + chunk.len() > 65536 {
                return Err(PtzError::Response);
            }
            bytes.extend_from_slice(&chunk);
        }
        let text = String::from_utf8(bytes).map_err(|_| PtzError::Response)?;
        if text.contains("NotAuthorized") || text.contains("FailedAuthentication") {
            return Err(PtzError::Authentication);
        }
        if !status.is_success() {
            return Err(PtzError::Response);
        }
        super::ptz_model::document(&text, &format!("{operation}Response"))?;
        Ok(text)
    }
}
