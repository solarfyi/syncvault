use anyhow::Result;
use protocol::{Message, PROTOCOL_VERSION, validate_hello};
use transport::{
    EndpointId, accept, bind, connect,
    message::{receive_message, send_message},
};

#[tokio::main]
async fn main() -> Result<()> {
    let endpoint = bind().await?;

    if let Some(id) = std::env::args().nth(1) {
        let peer: EndpointId = id.parse()?;
        let conn = connect(&endpoint, peer).await?;

        println!("Connected successfully!");

        let (mut send_stream, mut recv_stream) = conn.open_bi().await?;

        let msg = Message::Hello {
            version: PROTOCOL_VERSION,
            device_name: "sender_1".into(),
        };

        send_message(&mut send_stream, &msg).await?;

        let resp = receive_message(&mut recv_stream).await?;

        println!("device: {}", validate_hello(resp)?);

        conn.close(0u8.into(), b"Done");
    } else {
        endpoint.online().await;

        println!("Device ID: {}", endpoint.id());
        println!("Waiting for connection...");

        let conn = accept(&endpoint).await?;
        println!("Peer connected!");

        let (mut send_stream, mut recv_stream) = conn.accept_bi().await?;

        let msg = receive_message(&mut recv_stream).await?;

        println!("device: {}", validate_hello(msg)?);

        let resp = Message::Hello {
            version: PROTOCOL_VERSION,
            device_name: "receiver".into(),
        };

        send_message(&mut send_stream, &resp).await?;

        conn.closed().await;
    }

    endpoint.close().await;

    Ok(())
}
