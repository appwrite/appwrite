use crate::{Priority, Push};
use serde_json::{Value, json};

pub(super) fn background(m: &Push) -> bool {
    m.title.is_none() && m.body.is_none() && m.sound.is_none() && m.critical.is_none() && m.badge.is_none()
}

pub(super) fn priority(p: Priority) -> &'static str {
    match p {
        Priority::High => "10",
        Priority::Normal => "5",
    }
}

fn android(p: Priority) -> &'static str {
    match p {
        Priority::High => "high",
        Priority::Normal => "normal",
    }
}

fn flags(aps: &mut Value, m: &Push) {
    if let Some(badge) = m.badge {
        aps["badge"] = json!(badge);
    }
    if let Some(available) = m.content_available {
        aps["content-available"] = json!(u8::from(available));
    }
    if let Some(mutable) = m.mutable_content {
        aps["mutable-content"] = json!(u8::from(mutable));
    }
}

pub(super) fn apple(m: &Push) -> Value {
    let mut body = json!({});
    if let Some(title) = &m.title {
        body["aps"]["alert"]["title"] = json!(title);
    }
    if let Some(text) = &m.body {
        body["aps"]["alert"]["body"] = json!(text);
    }
    if let Some(data) = &m.data {
        body["data"] = data.clone();
    }
    if let Some(action) = &m.action {
        body["aps"]["category"] = json!(action);
    }
    // The PHP adapters test presence, including an explicit false.
    if m.critical.is_some() {
        body["aps"]["sound"] = json!({"critical":1,"name":m.sound.as_deref().unwrap_or("default"),"volume":1});
    } else if let Some(sound) = &m.sound {
        body["aps"]["sound"] = json!(sound);
    }
    flags(&mut body["aps"], m);
    if let Some(image) = &m.image {
        body["image"] = json!(image);
        body["aps"]["mutable-content"] = json!(1);
    }
    if background(m) {
        body["aps"]["content-available"] = json!(1);
    }
    body
}

pub(super) fn google(m: &Push) -> Value {
    let mut body = json!({});
    if let Some(title) = &m.title {
        body["notification"]["title"] = json!(title);
    }
    if let Some(text) = &m.body {
        body["notification"]["body"] = json!(text);
    }
    if let Some(data) = &m.data {
        body["data"] = data.clone();
    }
    if let Some(action) = &m.action {
        body["android"]["notification"]["click_action"] = json!(action);
        body["apns"]["payload"]["aps"]["category"] = json!(action);
    }
    if let Some(image) = &m.image {
        body["android"]["notification"]["image"] = json!(image);
        body["apns"]["payload"]["aps"]["mutable-content"] = json!(1);
        body["apns"]["fcm_options"]["image"] = json!(image);
    }
    if m.critical.is_some() {
        body["apns"]["payload"]["aps"]["sound"]["critical"] = json!(1);
    }
    if let Some(sound) = &m.sound {
        body["android"]["notification"]["sound"] = json!(sound);
        let value = &mut body["apns"]["payload"]["aps"]["sound"];
        if m.critical.is_some() {
            value["name"] = json!(sound);
        } else {
            *value = json!(sound);
        }
    }
    for (field, value) in [("icon", &m.icon), ("color", &m.color), ("tag", &m.tag), ("channel_id", &m.channel_id)] {
        if let Some(value) = value {
            body["android"]["notification"][field] = json!(value);
        }
    }
    if m.badge.is_some() || m.content_available.is_some() || m.mutable_content.is_some() {
        flags(&mut body["apns"]["payload"]["aps"], m);
    }
    if let Some(p) = m.priority {
        body["android"]["priority"] = json!(android(p));
        body["apns"]["headers"]["apns-priority"] = json!(priority(p));
    }
    if background(m) {
        body["apns"]["headers"]["apns-push-type"] = json!("background");
        body["apns"]["headers"]["apns-priority"] = json!("5");
        body["apns"]["payload"]["aps"]["content-available"] = json!(1);
    }
    body
}

pub(super) fn mock(m: &Push, to: &[String]) -> Value {
    let mut body = json!({"to":to,"title":m.title,"body":m.body,"data":m.data,"action":m.action,"sound":m.sound,
        "image":m.image,"icon":m.icon,"color":m.color,"tag":m.tag,"badge":m.badge,"contentAvailable":m.content_available,
        "critical":m.critical,"priority":m.priority.map(android),"channelId":m.channel_id,"mutableContent":m.mutable_content});
    if let Some(fields) = body.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
    body
}
