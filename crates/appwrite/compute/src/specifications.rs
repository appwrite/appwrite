//! The two compute specification lists expose the same choices.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub struct SpecificationType;

impl Parameter for SpecificationType {
    fn metadata(&self) -> Value {
        json!({"validator":"WhiteList","values":["runtimes","builds"],"default":"runtimes","optional":true,"strict":false})
    }
}
