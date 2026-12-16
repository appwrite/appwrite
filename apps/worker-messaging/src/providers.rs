//! Translate Messaging provider documents at the queue boundary. Never derive Debug for credentials.
use crate::text;
use serde_json::{Value, json};
use std::sync::Arc;
use utopia_dsn::Dsn;
use utopia_messaging::{
    Adapter, Error, Priority, Push, Sms,
    push::{Apns, Fcm, Mock},
    sms::{Category, Dlt, GeoSms, Provider, Sender},
};

pub type SmsRoute = Arc<dyn Adapter<Sms>>;

pub fn sms(name: &str, c: &Value, from: Option<String>) -> Result<SmsRoute, Error> {
    Ok(Arc::new(sender(name, c, from)?))
}

fn sender(name: &str, c: &Value, from: Option<String>) -> Result<Sender, Error> {
    let get = |key| text(c, key).to_owned();
    let key = get("apiKey");
    let provider = match name {
        "twilio" => Provider::Twilio {
            account_sid: get("accountSid"),
            auth_token: get("authToken"),
            from: None,
            service_sid: c["messagingServiceSid"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
        },
        "textmagic" => Provider::TextMagic { username: get("username"), key, from: None },
        "telesign" => Provider::Telesign { customer_id: get("customerId"), key },
        "telnyx" => Provider::Telnyx { key, from },
        "msg91" => {
            Provider::Msg91 { sender_id: get("senderId"), auth_key: get("authKey"), template_id: get("templateId") }
        }
        "vonage" => Provider::Vonage { key, secret: get("apiSecret"), from: None },
        "fast2sms" => Provider::Fast2Sms {
            key,
            dlt: c["useDLT"]
                .as_bool()
                .unwrap_or(true)
                .then(|| Dlt { sender_id: get("senderId"), message_id: get("messageId") }),
        },
        "inforu" => Provider::Inforu { sender_id: get("senderId"), token: key },
        "bird" if !key.is_empty() => Provider::Bird { key, from, category: Category::Transactional },
        "mock" => Provider::Mock {
            endpoint: "http://request-catcher-sms:5000/".into(),
            user: "username".into(),
            secret: "password".into(),
        },
        _ => return Err(Error::Configuration),
    };
    Sender::new(provider)
}

fn route(dsn: &Dsn, from: &str) -> Result<SmsRoute, Error> {
    Ok(Arc::new(internal_sender(dsn, from)?))
}

/// Build one internal SMS provider before applying geographic routing.
pub fn internal_sender(dsn: &Dsn, from: &str) -> Result<Sender, Error> {
    let attr = |v: Option<&[u8]>| String::from_utf8_lossy(v.unwrap_or_default()).into_owned();
    let user = attr(dsn.user());
    let pass = attr(dsn.password());
    let param = |key: &str| dsn.param(key).ok().flatten().map(|b| attr(Some(b)));
    let credentials = match dsn.host() {
        "twilio" => {
            json!({"accountSid":user,"authToken":pass,"messagingServiceSid":(from.starts_with("MG")&&from.len()==34).then_some(from)})
        }
        "textmagic" => json!({"username":user,"apiKey":pass}),
        "telesign" => json!({"customerId":user,"apiKey":pass}),
        "msg91" => json!({"senderId":user,"authKey":pass,"templateId":param("templateId").as_deref().unwrap_or(from)}),
        "vonage" => json!({"apiKey":user,"apiSecret":pass}),
        "fast2sms" => {
            json!({"senderId":user,"apiKey":pass,"messageId":param("messageId"),"useDLT":param("useDLT").map(|s| !s.is_empty() && s != "0")})
        }
        "inforu" => json!({"senderId":user,"apiKey":pass}),
        "mock" => Value::Null,
        _ => return Err(Error::Configuration),
    };
    sender(dsn.host(), &credentials, Some(from.to_owned()))
}

pub fn internal(dsns: &str, from: &str) -> Result<SmsRoute, Error> {
    if from.is_empty() {
        return Err(Error::Configuration);
    }
    let dsns =
        dsns.split(',').map(|s| Dsn::parse(s).map_err(|_| Error::Configuration)).collect::<Result<Vec<_>, _>>()?;
    if dsns.len() == 1 {
        return route(&dsns[0], from);
    }
    let default =
        dsns.iter().rev().find(|d| d.param("local").ok().flatten() == Some(b"default")).ok_or(Error::Configuration)?;
    let mut geo = GeoSms::new(route(default, from)?);
    for dsn in dsns {
        let Some(code) = dsn.param("local").ok().flatten().and_then(|b| std::str::from_utf8(b).ok()) else { continue };
        if !code.is_empty()
            && code != "default"
            && let Ok(local) = route(&dsn, from)
        {
            geo.set_local(code, local);
        }
    }
    Ok(Arc::new(geo))
}

pub fn push(name: &str, c: &Value, options: &Value) -> Result<Arc<dyn Adapter<Push>>, Error> {
    let get = |key| text(c, key).to_owned();
    Ok(match name {
        "apns" => Arc::new(Apns::new(
            get("authKey"),
            get("authKeyId"),
            get("teamId"),
            c["bundle"].as_str().unwrap_or(text(c, "bundleId")).to_owned(),
            options["sandbox"].as_bool().unwrap_or(false),
        )),
        "fcm" => Arc::new(Fcm::new(&c["serviceAccountJSON"].to_string())?),
        "mock" => Arc::new(Mock {
            client: utopia_client::Client::new().with_follow_redirects(false),
            endpoint: "http://request-catcher-webhook:5000/mock-push".into(),
        }),
        _ => return Err(Error::Configuration),
    })
}

pub fn notification(data: &Value, wake: bool) -> Push {
    let origin = Some("external".into());
    if wake {
        return Push {
            title: Some("New message".into()),
            priority: Some(Priority::High),
            mutable_content: Some(true),
            origin,
            ..Default::default()
        };
    }
    let get = |key: &str| data[key].as_str().map(str::to_owned);
    Push {
        title: get("title").filter(|s| !s.is_empty()),
        body: get("body").filter(|s| !s.is_empty()),
        data: data.get("data").filter(|d| !d.is_null()).cloned(),
        action: get("action"),
        sound: get("sound"),
        image: data["image"]["url"].as_str().map(str::to_owned),
        icon: get("icon"),
        color: get("color"),
        tag: get("tag"),
        badge: data["badge"].as_i64(),
        content_available: data["contentAvailable"].as_bool(),
        critical: data["critical"].as_bool(),
        priority: get("priority").map(|s| if s == "high" { Priority::High } else { Priority::Normal }),
        channel_id: get("channelId"),
        mutable_content: data["mutableContent"].as_bool(),
        origin,
    }
}
