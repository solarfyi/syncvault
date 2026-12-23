use anyhow::{Context, Ok, Result, bail};
use protocol::{Message, PROTOCOL_VERSION, validate_hello};
use std::path::Path;
use transport::{
  EndpointId, accept, bind, connect,
  file::{create_file_offer, hash_file, receive_file, send_file, validate_filename},
  message::{receive_message, send_message},
  peers::PeerStore,
};

#[tokio::main]
async fn main() -> Result<()> {
  let key_path = std::env::var("SYNCVAULT_KEY_FILE").unwrap_or_else(|_| "./key".to_owned());
  let key_file = Path::new(&key_path);
  let endpoint = bind(key_file).await?;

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

    let arg = std::env::args().nth(2).context("No file provided")?;
    let path = Path::new(&arg);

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
          Message::FileComplete => println!("file successfully sent"),
          Message::Error { message: e } => println!("file send unsuccessfull, error: {e}"),
          _ => bail!("incompatible message type"),
        }
      }
      Message::FileReject { reason: r } => println!("file rejected for reason: {r}"),
      _ => bail!("incompatible message type"),
    }

    conn.close(0u8.into(), b"Done");
  } else {
    endpoint.online().await;

    println!("Device ID: {}", endpoint.id());
    println!("Waiting for connection...");

    let conn = accept(&endpoint).await?;
    let remote_id = conn.remote_id();
    println!("Peer connected with key: {}", remote_id);

    let peers_path = Path::new("./peers.json");
    let mut peers = PeerStore::load(peers_path)?;

    let mut peer_perm_buf: String = "".into();

    if !peers.is_trusted(remote_id) {
      println!("Do you want to trust device: {remote_id} (y/n) ");

      peer_perm_buf.clear();
      let _ = std::io::stdin().read_line(&mut peer_perm_buf)?;

      if peer_perm_buf.to_ascii_lowercase().trim() == "y" {
        peers.trust_peer(remote_id);
        peers.save(peers_path)?;
      } else {
        conn.close(1u8.into(), b"Id not trusted");
        endpoint.close().await;

        return Ok(());
      }
    }

    let (mut send_stream, mut recv_stream) = conn.accept_bi().await?;

    let msg = receive_message(&mut recv_stream).await?;

    println!("device: {}", validate_hello(msg)?);

    let resp = Message::Hello {
      version: PROTOCOL_VERSION,
      device_name: "receiver".into(),
    };

    send_message(&mut send_stream, &resp).await?;

    let file = receive_message(&mut recv_stream).await?;

    let (name, size, hash) = match file {
      Message::FileOffer {
        name: n,
        size: s,
        hash: h,
      } => {
        println!("===| FileOffer: {n} |===");
        println!("size: {s}");
        println!("hash: {h:?}");
        (n, s, h)
      }
      _ => bail!("incompatible message type"),
    };

    println!("Accept file? (y/n)");
    let mut perm_buf: String = "".into();

    if let Err(err) = validate_filename(&name) {
      send_message(
        &mut send_stream,
        &Message::FileReject {
          reason: err.to_string(),
        },
      )
      .await?;

      conn.closed().await;
      endpoint.close().await;

      return Ok(());
    }

    tokio::fs::create_dir_all(Path::new("./downloads")).await?;

    let dest = Path::new("./downloads").join(name);

    if dest.exists() {
      send_message(
        &mut send_stream,
        &Message::FileReject {
          reason: "file already exists on host".into(),
        },
      )
      .await?;

      conn.closed().await;
      endpoint.close().await;

      return Ok(());
    }

    loop {
      perm_buf.clear();
      let read = std::io::stdin().read_line(&mut perm_buf)?;

      if perm_buf.to_ascii_lowercase().trim() == "y" {
        send_message(&mut send_stream, &Message::FileAccept).await?;
        receive_file(&mut recv_stream, &dest, size).await?;
        if hash_file(&dest)? == hash {
          send_message(&mut send_stream, &Message::FileComplete).await?;
        } else {
          tokio::fs::remove_file(dest).await?;
          send_message(
            &mut send_stream,
            &Message::Error {
              message: "file hash didn't match".into(),
            },
          )
          .await?;
        }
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
