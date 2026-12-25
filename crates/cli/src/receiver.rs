use anyhow::bail;
use protocol::{Message, PROTOCOL_VERSION, validate_hello};
use std::path::Path;
use transport::{
  Connection, Endpoint,
  file::{hash_file, receive_file, validate_filename},
  message::{receive_message, send_message},
  peers::PeerStore,
};

pub async fn run_receiver(endpoint: &Endpoint) -> anyhow::Result<()> {
  endpoint.online().await;
  println!("Device ID: {}", endpoint.id());

  println!("Waiting for connection...");
  while let Some(incoming) = endpoint.accept().await {
    match incoming.await {
      Ok(conn) => {
        if let Err(e) = handle_conn(conn).await {
          eprintln!("Connection failed: {e}");
        }
      }
      Err(e) => {
        eprintln!("Handshake failed: {e}");
      }
    }

    println!("Waiting for connection...");
  }
  Ok(())
}

async fn handle_conn(conn: Connection) -> anyhow::Result<()> {
  let remote_id = conn.remote_id();
  println!("Peer connected");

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

      return Ok(());
    }
  } else {
    println!("accepting trusted device")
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
      println!("====| End Of Offer |====");
      (n, s, h)
    }
    _ => bail!("incompatible message type"),
  };

  if let Err(err) = validate_filename(&name) {
    send_message(
      &mut send_stream,
      &Message::FileReject {
        reason: err.to_string(),
      },
    )
    .await?;

    conn.closed().await;

    return Ok(());
  }

  tokio::fs::create_dir_all(Path::new("./downloads")).await?;

  let dest = Path::new("./downloads").join(name);

  let mut perm_buf: String = "".into();

  let (target, overwrite) = if dest.exists() {
    println!("File already exists. Overwrite, make copy or deny? (o/c/d)");

    let overwrite = loop {
      perm_buf.clear();
      let read = std::io::stdin().read_line(&mut perm_buf)?;

      match perm_buf.trim().to_ascii_lowercase().as_str() {
        "o" => break true,
        "c" => break false,
        "d" | "" if read == 0 || perm_buf.trim().eq_ignore_ascii_case("d") => {
          send_message(
            &mut send_stream,
            &Message::FileReject {
              reason: "User denied file".into(),
            },
          )
          .await?;

          conn.closed().await;
          return Ok(());
        }
        _ => println!("Invalid response, select o/c/d"),
      }
    };

    let target = if overwrite {
      dest.clone()
    } else {
      let stem = dest.file_stem().unwrap_or_default().to_string_lossy();
      let ext = dest.extension().map(|e| e.to_string_lossy());
      let mut i = 1;

      loop {
        let filename = match &ext {
          Some(ext) => format!("{stem} ({i}).{ext}"),
          None => format!("{stem} ({i})"),
        };

        let candidate = dest.with_file_name(filename);

        if !candidate.exists() {
          break candidate;
        }

        i += 1;
      }
    };

    (target, overwrite)
  } else {
    (dest, false)
  };

  println!("Accept file as {}? (y/n)", target.display());

  loop {
    perm_buf.clear();
    let read = std::io::stdin().read_line(&mut perm_buf)?;

    if perm_buf.to_ascii_lowercase().trim() == "y" {
      let temp_dir = tempfile::tempdir_in("./downloads")?;
      let temp_path = temp_dir.path().join("transfer.tmp");

      send_message(&mut send_stream, &Message::FileAccept).await?;

      let result: anyhow::Result<()> = async {
        receive_file(&mut recv_stream, &temp_path, size).await?;

        anyhow::ensure!(hash_file(&temp_path)? == hash, "File hash didn't match");

        if overwrite {
          tokio::fs::rename(&temp_path, &target).await?;
        } else {
          tokio::fs::hard_link(&temp_path, &target).await?;
        }

        Ok(())
      }
      .await;

      match result {
        Ok(()) => {
          send_message(&mut send_stream, &Message::FileComplete).await?;
        }
        Err(e) => {
          send_message(
            &mut send_stream,
            &Message::Error {
              message: e.to_string(),
            },
          )
          .await?;
        }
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
  Ok(())
}
