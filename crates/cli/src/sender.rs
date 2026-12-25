use std::path::Path;

use anyhow::bail;
use protocol::{Message, PROTOCOL_VERSION, validate_hello};
use transport::{
  Endpoint, EndpointId, connect,
  file::{create_file_offer, send_file},
  message::{receive_message, send_message},
};

pub async fn run_sender(endpoint: &Endpoint, peer: EndpointId, path: &Path) -> anyhow::Result<()> {
  let conn = connect(endpoint, peer).await?;

  println!("Connected successfully!");

  let (mut send_stream, mut recv_stream) = conn.open_bi().await?;

  let msg = Message::Hello {
    version: PROTOCOL_VERSION,
    device_name: "sender_1".into(),
  };

  send_message(&mut send_stream, &msg).await?;

  let resp = receive_message(&mut recv_stream).await?;

  println!("device: {}", validate_hello(resp)?);

  let offer = create_file_offer(path)?;
  send_message(&mut send_stream, &offer).await?;

  let file_resp = receive_message(&mut recv_stream).await?;

  match file_resp {
    Message::FileAccept => {
      println!("file accpeted");
      send_file(&mut send_stream, path).await?;
      println!("file data sent");
      let file_complete = receive_message(&mut recv_stream).await?;

      match file_complete {
        Message::FileComplete => {
          println!("file successfully sent");
        }
        Message::Error { message: e } => {
          println!("file send unsuccessfull, error: {e}");
        }
        _ => bail!("incompatible message type"),
      }
    }
    Message::FileReject { reason: r } => {
      println!("file rejected for reason: {r}");
    }
    _ => bail!("incompatible message type"),
  }

  conn.close(0u8.into(), b"Done");
  Ok(())
}
