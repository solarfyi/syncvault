use anyhow::{Context, ensure};
use blake3::Hasher;
use protocol::Message;
use std::{
    fs::{File, metadata},
    io::Read,
    path::Path,
};

pub fn create_file_offer(path: &Path) -> anyhow::Result<Message> {
    let name = path
        .file_name()
        .context("invalid file name")?
        .to_str()
        .context("error converting file name to str")?
        .to_owned();

    ensure!(metadata(path)?.is_file());
    let length = metadata(path)?.len();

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

    let hash = *hasher.finalize().as_bytes();

    Ok(Message::FileOffer {
        name,
        size: length,
        hash,
    })
}
