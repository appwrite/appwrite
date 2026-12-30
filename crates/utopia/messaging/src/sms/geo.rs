use super::tracking;
use crate::{Adapter, Channel, Error, Failure, Sms, Status};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;

/// Country calling codes from PHP GEOSMS, sorted lexicographically for binary search.
pub fn calling_code(number: &str) -> Option<&'static str> {
    const CODES: &[&str] = &[
        "1", "20", "211", "212", "213", "216", "218", "220", "221", "222", "223", "224", "225", "226", "227", "228",
        "229", "230", "231", "232", "233", "234", "235", "236", "237", "238", "239", "240", "241", "242", "243", "244",
        "245", "246", "247", "248", "249", "250", "251", "252", "253", "254", "255", "256", "257", "258", "260", "261",
        "262", "263", "264", "265", "266", "267", "268", "269", "27", "290", "291", "297", "298", "299", "30", "31",
        "32", "33", "34", "350", "351", "352", "353", "354", "355", "356", "357", "358", "359", "36", "370", "371",
        "372", "373", "374", "375", "376", "377", "378", "380", "381", "382", "383", "385", "386", "387", "389", "39",
        "40", "41", "420", "421", "423", "43", "44", "45", "46", "47", "48", "49", "500", "501", "502", "503", "504",
        "505", "506", "507", "508", "509", "51", "52", "53", "54", "55", "56", "57", "58", "590", "591", "592", "593",
        "594", "595", "596", "597", "598", "599", "60", "61", "62", "63", "64", "65", "66", "670", "671", "672", "673",
        "674", "675", "676", "677", "678", "679", "680", "681", "682", "683", "685", "686", "687", "688", "689", "690",
        "691", "692", "7", "81", "82", "84", "850", "852", "853", "855", "856", "86", "880", "886", "90", "91", "92",
        "93", "94", "95", "960", "961", "962", "963", "964", "965", "966", "967", "968", "970", "971", "972", "973",
        "974", "975", "976", "977", "98", "992", "993", "994", "995", "996", "998",
    ];
    let digits = number.replace(['+', ' ', '(', ')', '-'], "");
    let digits = digits.strip_prefix("00").or_else(|| digits.strip_prefix("011")).unwrap_or(&digits);
    (1..=3).rev().find_map(|len| {
        let prefix = digits.get(..len)?;
        CODES.binary_search(&prefix).ok().map(|index| CODES[index])
    })
}

type Route = Arc<dyn Adapter<Sms>>;

/// Route by adapter identity. Different accounts can use the same provider.
pub struct GeoSms {
    default: Route,
    local: HashMap<String, Route>,
}

impl GeoSms {
    pub fn new(default: Route) -> Self {
        Self { default, local: HashMap::new() }
    }
    pub fn set_local(&mut self, code: &str, adapter: Route) {
        self.local.insert(code.into(), adapter);
    }

    fn batches(&self, to: &[String]) -> Vec<(&dyn Adapter<Sms>, Vec<usize>)> {
        let mut groups: Vec<(&Route, Vec<usize>)> = Vec::new();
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
