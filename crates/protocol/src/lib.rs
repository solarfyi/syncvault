use anyhow::{Ok, bail, ensure};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub enum Message {
    Hello {
        version: u16,
        device_name: String,
    },
    FileOffer {
        name: String,
        size: u64,
        hash: [u8; 32],
    },
    FileAccept,
    FileReject {
        reason: String,
    },
    FileComplete,
    Error {
        message: String,
    },
}

impl Message {
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

pub fn validate_hello(msg: Message) -> anyhow::Result<String> {
    match msg {
        Message::Hello {
            version: v,
            device_name: d,
        } => {
            ensure!(v == PROTOCOL_VERSION, "incompatible protocol version");
            Ok(d)
        }
        _ => bail!("incompatible message type"),
    }
}
