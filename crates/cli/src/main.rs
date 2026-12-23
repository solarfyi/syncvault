use std::path::Path;

use anyhow::{Result, bail};
use protocol::{Message, PROTOCOL_VERSION, validate_hello};
use transport::{
  EndpointId, accept, bind, connect,
  file::create_file_offer,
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

    if let Some(file) = std::env::args().nth(2) {
      let path = Path::new(&file);

      let offer = create_file_offer(path)?;
      send_message(&mut send_stream, &offer).await?;
    } else {
      bail!("no file provided")
    }

    let file_resp = receive_message(&mut recv_stream).await?;

    match file_resp {
      Message::FileAccept => println!("file accpeted"),
      Message::FileReject { reason: r } => println!("file rejected for reason: {r}"),
      _ => bail!("incompatible message type"),
    }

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

    let file = receive_message(&mut recv_stream).await?;

    match file {
      Message::FileOffer {
        name: n,
        size: s,
        hash: h,
      } => {
        println!("===| FileOffer: {n} |===");
        println!("size: {s}");
        println!("hash: {h:?}");
      }
      _ => bail!("incompatible message type"),
    }

    println!("Accept file? (y/n)");
    let mut perm_buf: String = "".into();

    loop {
      perm_buf.clear();
      let read = std::io::stdin().read_line(&mut perm_buf)?;

      if perm_buf.to_ascii_lowercase().trim() == "y" {
        send_message(&mut send_stream, &Message::FileAccept).await?;
        break;
      } else if perm_buf.to_ascii_lowercase().trim() == "n" {
        send_message(
          &mut send_stream,
          &Message::FileReject {
            reason: "user denied file".into(),
          },
        )
        .await?;
        break;
      } else if read == 0 {
        send_message(
          &mut send_stream,
          &Message::FileReject {
            reason: "end of user input".into(),
          },
        )
        .await?;
        break;
      } else {
        println!("invalid response select y/n");
      }
    }

    conn.closed().await;
  }

  endpoint.close().await;

  Ok(())
}
