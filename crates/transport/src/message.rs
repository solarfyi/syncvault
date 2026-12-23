use std::str::from_utf8;

use anyhow::{Ok, ensure};
use iroh::endpoint::{RecvStream, SendStream};
use protocol::Message;

const MAX_MESSAGE_SIZE: u32 = 65_536;

pub async fn send_message(stream: &mut SendStream, msg: &Message) -> anyhow::Result<()> {
    let msg = msg.to_json()?;
    let msg_b = msg.as_bytes();

    let length = u32::try_from(msg_b.len())?;

    anyhow::ensure!(
        length <= MAX_MESSAGE_SIZE,
        "Message exceeds maximum size of 64KiB."
    );

    stream.write_all(&length.to_be_bytes()).await?;
    stream.write_all(msg_b).await?;

    Ok(())
}

pub async fn receive_message(stream: &mut RecvStream) -> anyhow::Result<Message> {
    let mut buf: [u8; 4] = [0; 4];
    stream.read_exact(&mut buf).await?;

    let header = u32::from_be_bytes(buf);

    ensure!(
        header <= MAX_MESSAGE_SIZE,
        "Message exceeds maximum size of 64KiB"
    );

    let mut msg_buf: Vec<u8> = vec![0; header as usize];

    stream.read_exact(&mut msg_buf).await?;

    let msg = Message::from_json(from_utf8(&msg_buf)?)?;

    Ok(msg)
}
