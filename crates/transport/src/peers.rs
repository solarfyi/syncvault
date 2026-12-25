use anyhow::bail;
use iroh::EndpointId;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::ErrorKind, path::Path};

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct PeerStore {
  peers: HashSet<String>,
}

impl PeerStore {
  pub fn load(path: &Path) -> anyhow::Result<Self> {
    match std::fs::read(path) {
      Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
      Err(e) => {
        if e.kind() == ErrorKind::NotFound {
          Ok(Self::default())
        } else {
          bail!(e)
        }
      }
    }
  }

  pub fn save(&self, path: &Path) -> anyhow::Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(self)?)?;
    Ok(())
  }

  pub fn trust_peer(&mut self, id: EndpointId) -> bool {
    self.peers.insert(id.to_string())
  }

  pub fn remove_peer(&mut self, id: EndpointId) -> bool {
    self.peers.remove(&id.to_string())
  }

  pub fn is_trusted(&self, id: EndpointId) -> bool {
    self.peers.contains(&id.to_string())
  }

  pub fn list_peers(&self) -> &HashSet<String> {
    &self.peers
  }
}
