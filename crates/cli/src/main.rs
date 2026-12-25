mod args;
mod receiver;
mod sender;
use crate::{args::PeerCommand, receiver::run_receiver, sender::run_sender};
use anyhow::Result;
use args::{Cli, Command};
use clap::Parser;
use std::path::Path;
use transport::{bind, peers::PeerStore};

#[tokio::main]
async fn main() -> Result<()> {
  let key_path = std::env::var("SYNCVAULT_KEY_FILE").unwrap_or_else(|_| "./key".to_owned());
  let key_file = Path::new(&key_path);
  let endpoint = bind(key_file).await?;

  let peersfile = Path::new("./peers.json");
  let mut peers = PeerStore::load(peersfile)?;

  let cli = Cli::parse();

  match cli.command {
    Command::Send { id, file: f } => run_sender(&endpoint, id.parse()?, &f).await?,
    Command::Listen => run_receiver(&endpoint).await?,
    Command::Id => println!("{}", endpoint.id()),
    Command::Peers { command: c } => match c {
      PeerCommand::Add { id } => {
        peers.trust_peer(id.parse()?);
        peers.save(peersfile)?;
      }
      PeerCommand::Remove { id } => {
        peers.remove_peer(id.parse()?);
        peers.save(peersfile)?;
      }
      PeerCommand::List => {
        for peer in peers.list_peers() {
          println!("{peer}");
        }
      }
    },
  }

  endpoint.close().await;

  Ok(())
}
