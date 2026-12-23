use anyhow::bail;
use iroh::SecretKey;
use std::{
  io::{ErrorKind, Write},
  path::Path,
};

pub fn load_or_create_identity(key_file: &Path) -> anyhow::Result<SecretKey> {
  match std::fs::read(key_file) {
    Ok(bytes) => Ok(SecretKey::from_bytes(&bytes.as_slice().try_into()?)),
    Err(e) => {
      if e.kind() == ErrorKind::NotFound {
        let key = SecretKey::generate();
        let mut f = std::fs::OpenOptions::new()
          .create_new(true)
          .write(true)
          .open(key_file)?;

        f.write_all(&key.to_bytes())?;

        Ok(key)
      } else {
        bail!(e)
      }
    }
  }
}
