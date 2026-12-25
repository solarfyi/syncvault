pub mod file;
pub mod identity;
pub mod message;
pub mod peers;
use crate::identity::load_or_create_identity;
use anyhow::{Context, Result};
use iroh::endpoint::presets;
pub use iroh::{
  endpoint::Connection,
  {Endpoint, EndpointId},
};
use std::path::Path;

const ALPN: &[u8] = b"syncvault/1";

pub async fn bind(key_file: &Path) -> Result<Endpoint> {
  let key = load_or_create_identity(key_file)?;
  Ok(
    Endpoint::builder(presets::N0)
      .alpns(vec![ALPN.to_vec()])
      .secret_key(key)
      .bind()
      .await?,
  )
}

pub async fn connect(endpoint: &Endpoint, peer: EndpointId) -> Result<Connection> {
  Ok(endpoint.connect(peer, ALPN).await?)
}

pub async fn accept(endpoint: &Endpoint) -> Result<Connection> {
  let incoming = endpoint.accept().await.context("Endpoint closed")?;

  Ok(incoming.await?)
}
