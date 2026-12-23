use anyhow::{Context, Result};
pub mod file;
pub mod message;
use iroh::{
    Endpoint,
    endpoint::{Connection, presets},
};

pub use iroh::EndpointId;

const ALPN: &[u8] = b"syncvault/1";

pub async fn bind() -> Result<Endpoint> {
    Ok(Endpoint::builder(presets::N0)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await?)
}

pub async fn connect(endpoint: &Endpoint, peer: EndpointId) -> Result<Connection> {
    Ok(endpoint.connect(peer, ALPN).await?)
}

pub async fn accept(endpoint: &Endpoint) -> Result<Connection> {
    let incoming = endpoint.accept().await.context("Endpoint closed")?;

    Ok(incoming.await?)
}
