use anyhow::{Context, Ok, ensure};
use blake3::Hasher;
use iroh::endpoint::{RecvStream, SendStream};
use protocol::Message;
use std::{
  fs::{File, metadata},
  io::Read,
  path::Path,
};
use tokio::{
  fs::OpenOptions,
  io::{AsyncReadExt, AsyncWriteExt},
};

pub fn hash_file(path: &Path) -> anyhow::Result<[u8; 32]> {
  ensure!(metadata(path)?.is_file());

  let mut hasher = Hasher::new();

  let mut file = File::open(path)?;

  let mut buf: [u8; 8_192] = [0; 8192];

  loop {
    let n = file.read(&mut buf[..])?;

    if n == 0 {
      break;
    }
    hasher.update(&buf[..n]);
  }

  Ok(*hasher.finalize().as_bytes())
}

pub fn create_file_offer(path: &Path) -> anyhow::Result<Message> {
  let name = path
    .file_name()
    .context("invalid file name")?
    .to_str()
    .context("error converting file name to str")?
    .to_owned();

  let length = metadata(path)?.len();

  let hash = hash_file(path)?;

  Ok(Message::FileOffer {
    name,
    size: length,
    hash,
  })
}

pub async fn send_file(stream: &mut SendStream, path: &Path) -> anyhow::Result<()> {
  let mut file = tokio::fs::File::open(path).await?;

  let mut buf: [u8; 65536] = [0; 65536];

  loop {
    let n = file.read(&mut buf).await?;
    if n == 0 {
      break;
    }
    stream.write_all(&buf[..n]).await?;
  }
  Ok(())
}

pub async fn receive_file(stream: &mut RecvStream, path: &Path, size: u64) -> anyhow::Result<()> {
  let mut file = OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(path)
    .await?;

  let mut buf: [u8; 65536] = [0; 65536];

  let mut remaining = size;

  while remaining > 0 {
    let n = remaining.min(buf.len() as u64) as usize;
    stream.read_exact(&mut buf[..n]).await?;
    file.write_all(&buf[..n]).await?;
    remaining -= n as u64;
  }

  file.flush().await?;

  Ok(())
}

pub fn validate_filename(filename: &str) -> anyhow::Result<()> {
  ensure!(
    !filename.is_empty()
      && !filename.contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*'])
      && !filename.ends_with([' ', '.'])
      && !filename.chars().any(char::is_control),
    "invalid filename"
  );
  let stem = filename
    .split('.')
    .next()
    .unwrap_or("")
    .trim_end()
    .to_ascii_uppercase();

  ensure!(
    !matches!(
      stem.as_str(),
      "CON"
        | "PRN"
        | "AUX"
        | "NUL"
        | "COM1"
        | "COM2"
        | "COM3"
        | "COM4"
        | "COM5"
        | "COM6"
        | "COM7"
        | "COM8"
        | "COM9"
        | "LPT1"
        | "LPT2"
        | "LPT3"
        | "LPT4"
        | "LPT5"
        | "LPT6"
        | "LPT7"
        | "LPT8"
        | "LPT9"
        | "COM¹"
        | "COM²"
        | "COM³"
        | "LPT¹"
        | "LPT²"
        | "LPT³"
    ),
    "reserved Windows filename"
  );
  Ok(())
}
