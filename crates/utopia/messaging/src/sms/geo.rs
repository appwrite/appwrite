use super::tracking;
use crate::{Adapter, Channel, Error, Failure, Sms, Status};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;

/// Country calling codes from PHP GEOSMS, matched longest first.
pub fn calling_code(number: &str) -> Option<&'static str> {
    const CODES: &[&str] = &[
        "213", "376", "244", "54", "374", "297", "61", "43", "994", "973", "880", "375", "32", "501", "229", "975",
        "591", "387", "267", "55", "673", "359", "226", "257", "855", "237", "238", "236", "56", "86", "57", "269",
        "242", "682", "506", "385", "53", "357", "420", "45", "253", "593", "20", "503", "240", "291", "372", "251",
        "500", "298", "679", "358", "33", "594", "689", "241", "220", "995", "49", "233", "350", "30", "299", "590",
        "671", "502", "224", "245", "592", "509", "504", "852", "36", "354", "91", "62", "98", "964", "353", "972",
        "39", "81", "962", "254", "686", "850", "82", "965", "996", "856", "371", "961", "266", "231", "218", "423",
        "370", "352", "853", "389", "261", "265", "60", "960", "223", "356", "692", "596", "222", "52", "691", "373",
        "377", "976", "212", "258", "95", "264", "674", "977", "31", "687", "64", "505", "227", "234", "683", "672",
        "670", "47", "968", "680", "507", "675", "595", "51", "63", "48", "351", "974", "262", "40", "7", "250", "378",
        "239", "966", "221", "381", "248", "232", "65", "421", "386", "677", "252", "27", "34", "94", "290", "249",
        "597", "268", "46", "41", "963", "886", "66", "228", "676", "216", "90", "688", "256", "380", "971", "44",
        "598", "1", "678", "58", "84", "681", "967", "260", "255", "263",
    ];
    let digits = number.replace(['+', ' ', '(', ')', '-'], "");
    let digits = digits.strip_prefix("00").or_else(|| digits.strip_prefix("011")).unwrap_or(&digits);
    CODES.iter().copied().filter(|code| digits.starts_with(code)).max_by_key(|code| code.len())
}

/// Route by adapter identity. Different accounts can use the same provider.
pub struct GeoSms {
    default: Arc<dyn Adapter<Sms>>,
    local: HashMap<String, Arc<dyn Adapter<Sms>>>,
}

impl GeoSms {
    pub fn new(default: Arc<dyn Adapter<Sms>>) -> Self {
        Self { default, local: HashMap::new() }
    }
    pub fn set_local(&mut self, code: &str, adapter: Arc<dyn Adapter<Sms>>) {
        self.local.insert(code.into(), adapter);
    }

    fn batches(&self, to: &[String]) -> Vec<(&dyn Adapter<Sms>, Vec<usize>)> {
        let mut groups: Vec<(&Arc<dyn Adapter<Sms>>, Vec<usize>)> = Vec::new();
        for (i, number) in to.iter().enumerate() {
            let adapter = calling_code(number).and_then(|code| self.local.get(code)).unwrap_or(&self.default);
            if let Some((_, indices)) = groups.iter_mut().find(|(other, _)| Arc::ptr_eq(other, adapter)) {
                indices.push(i);
            } else {
                groups.push((adapter, vec![i]));
            }
        }
        let mut batches = Vec::new();
        for (adapter, indices) in groups {
            for chunk in indices.chunks(adapter.max_messages_per_request().max(1)) {
                batches.push((adapter.as_ref(), chunk.to_vec()));
            }
        }
        batches
    }
}

#[async_trait]
impl Adapter<Sms> for GeoSms {
    fn name(&self) -> &'static str {
        "GEOSMS"
    }
    fn channel(&self) -> Channel {
        Channel::Sms
    }
    fn max_messages_per_request(&self) -> usize {
        usize::MAX
    }
    async fn process(&self, message: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        let batches = self.batches(to);
        let mut results = vec![Status::Unconfirmed("Missing provider result"); to.len()];
        for (index, (adapter, indices)) in batches.iter().enumerate() {
            let mut payload = message.clone();
            if batches.len() > 1 {
                let suffix = format!("-{}", index + 1);
                for key in ["CRQID", "UUID"] {
                    if let Some(value) = payload.metadata.get_mut(key) {
                        let original = tracking(value)?;
                        *value = format!("{}{suffix}", &original[..original.len().min(80 - suffix.len())]).into();
                    }
                }
            }
            let recipients: Vec<_> = indices.iter().map(|&i| to[i].clone()).collect();
            let replies = adapter.process(&payload, &recipients).await.unwrap_or_else(|_| {
                vec![Status::Failure(Failure::rejected("SMS adapter rejected request", "")); indices.len()]
            });
            for (&i, status) in indices.iter().zip(replies) {
                results[i] = status;
            }
        }
        Ok(results)
    }
}
