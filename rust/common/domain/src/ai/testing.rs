//! Settings in memory.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::{Settings, StoreError};

#[derive(Default)]
pub struct Kept(Mutex<HashMap<String, String>>);

impl Settings for Kept {
    fn setting(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap().get(key).cloned()
    }
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
}
