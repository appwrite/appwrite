//! XCP scalars and ordered collections. Whitespace and quotes are part of the signature.
use quick_xml::{
    Reader,
    escape::{escape, unescape},
    events::Event,
};
use serde_json::{Map, Value};

fn field(key: &str, value: &Value) -> String {
    match value {
        Value::Array(values) => {
            let mut lines = vec![format!("<item key=\"{key}\">"), "<dt_array>".into()];
            for (i, v) in values.iter().enumerate() {
                if key == "nameserver_list" {
                    lines.push(format!(
                        "<dt_assoc>\n{}\n{}\n</dt_assoc>",
                        field("name", v),
                        field("sortorder", &Value::from(i))
                    ));
                } else {
                    lines.push(field(&i.to_string(), v));
                }
            }
            lines.extend(["</dt_array>".into(), "</item>".into()]);
            lines.join("\n")
        }
        Value::Object(_) => {
            let quote = if matches!(key, "owner" | "admin" | "tech" | "billing") { "'" } else { "\"" };
            format!("<item key={quote}{key}{quote}>\n{}\n</item>", assoc(value))
        }
        _ => {
            let value = match value {
                Value::String(s) => s.clone(),
                Value::Number(n) if n.is_f64() => n.as_f64().unwrap().to_string(),
                _ => value.to_string(),
            };
            format!("<item key='{key}'>{}</item>", escape(value))
        }
    }
}
fn assoc(attributes: &Value) -> String {
    let mut fields = vec!["<dt_assoc>".to_string()];
    for (key, value) in attributes.as_object().expect("XCP attributes") {
        fields.push(field(key, value));
    }
    fields.push("</dt_assoc>".into());
    fields.join("\n")
}
pub(super) fn envelope(action: &str, domain: Option<&str>, attributes: &Value) -> String {
    let object = if action == "CANCEL_PENDING_ORDERS" { "ORDER" } else { "DOMAIN" };
    let domain = domain.map(|d| field("domain", &Value::from(d))).unwrap_or_default();
    let attributes = field("attributes", attributes);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!DOCTYPE OPS_envelope SYSTEM 'ops.dtd'>
<OPS_envelope>
<header>
<version>0.9</version>
</header>
<body>
<data_block>
<dt_assoc>
<item key='protocol'>XCP</item>
<item key='object'>{object}</item>
<item key='action'>{action}</item>
{domain}
{attributes}
</dt_assoc>
</data_block>
</body>
</OPS_envelope>"#
    )
}

struct Node {
    name: String,
    key: Option<String>,
    text: String,
    children: Vec<Node>,
}
impl Node {
    fn single(mut self, name: &str) -> Option<Node> {
        if self.children.len() != 1 || !self.text.trim().is_empty() {
            return None;
        }
        self.children.pop().filter(|n| n.name == name)
    }
    fn value(self) -> Option<Value> {
        if self.name == "item" && self.children.is_empty() {
            return Some(Value::String(self.text));
        }
        if !self.text.trim().is_empty() {
            return None;
        }
        match self.name.as_str() {
            "item" if self.children.len() == 1 => self.children.into_iter().next()?.value(),
            "dt_array" => self.children.into_iter().map(Node::value).collect::<Option<Vec<_>>>().map(Value::Array),
            "dt_assoc" => {
                let mut fields = Map::new();
                for mut item in self.children {
                    if item.name != "item" || fields.insert(item.key.take()?, item.value()?).is_some() {
                        return None;
                    }
                }
                Some(Value::Object(fields))
            }
            _ => None,
        }
    }
}

// Read the entire envelope, including its closing tags, before trusting a receipt.
pub(super) fn parse(bytes: &[u8]) -> Option<Value> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().expand_empty_elements = true;
    let mut stack: Vec<Node> = vec![];
    let mut root = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(start) => {
                if root.is_some() || stack.len() >= 64 {
                    return None;
                }
                let name = std::str::from_utf8(start.name().as_ref()).ok()?.to_owned();
                let mut key = None;
                for attr in start.attributes() {
                    let attr = attr.ok()?;
                    if attr.key.as_ref() == b"key" {
                        key = Some(unescape(std::str::from_utf8(&attr.value).ok()?).ok()?.into_owned());
                    }
                }
                stack.push(Node { name, key, text: String::new(), children: vec![] });
            }
            Event::End(_) => {
                let node = stack.pop()?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Event::Text(t) => {
                let text = std::str::from_utf8(t.as_ref()).ok()?;
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(text);
                } else if !text.trim().is_empty() {
                    return None;
                }
            }
            Event::CData(t) => stack.last_mut()?.text.push_str(std::str::from_utf8(&t).ok()?),
            Event::GeneralRef(r) => {
                let entity = format!("&{};", std::str::from_utf8(&r).ok()?);
                stack.last_mut()?.text.push_str(&unescape(&entity).ok()?);
            }
            Event::Eof => break,
            Event::Decl(_) | Event::DocType(_) if root.is_none() && stack.is_empty() => (),
            Event::Comment(_) => (),
            _ => return None,
        }
    }
    let mut root = root?;
    if !stack.is_empty() || root.name != "OPS_envelope" {
        return None;
    }
    root.children.retain(|n| n.name != "header");
    root.single("body")?.single("data_block")?.single("dt_assoc")?.value()
}
