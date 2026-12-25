use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
pub struct Cli {
  #[command(subcommand)]
  pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
  Listen,
  Id,
  Send {
    id: String,
    file: PathBuf,
  },
  Peers {
    #[command(subcommand)]
    command: PeerCommand,
  },
}

#[derive(Debug, Subcommand)]
pub enum PeerCommand {
  List,
  Add { id: String },
  Remove { id: String },
}
