//! Language servers that listen on a port instead of using their input and output.

use std::{io, net::Ipv4Addr, sync::Arc, time::Duration};

use tokio::{
    io::DuplexStream,
    net::TcpStream,
    process::{ChildStdin, ChildStdout},
    sync::Notify,
};

const RETRY_AFTER: Duration = Duration::from_millis(100);

/// A port that nothing uses at the moment.
pub(crate) fn find_free() -> io::Result<u16> {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// Passes messages between the editor and a server until either is gone. `connected` is notified
/// once the server accepts connections, or never will.
///
/// The process must be [tethered](nelix_stdx::process::tethered), so that it ends with `stdin`.
pub(crate) async fn connect(
    port: u16,
    mut editor: DuplexStream,
    stdin: ChildStdin,
    mut stdout: ChildStdout,
    connected: Arc<Notify>,
) {
    let talk = async {
        let mut server = wait_for_server(port).await;
        connected.notify_one();
        tokio::io::copy_bidirectional(&mut editor, &mut server).await
    };
    // What the server prints has to be read, or it would stop once the pipe is full.
    let run = async { tokio::io::copy(&mut stdout, &mut tokio::io::sink()).await };
    tokio::select! {
        result = talk => {
            if let Err(err) = result {
                log::info!("lost the connection to port {port}: {err}");
            }
        }
        _ = run => {}
    }
    connected.notify_one();
    drop(stdin);
}

/// Some servers load the whole project before they listen, so there is no limit here. The caller
/// gives up when the process ends.
async fn wait_for_server(port: u16) -> TcpStream {
    loop {
        if let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await
            && !is_connected_to_itself(&stream)
        {
            return stream;
        }
        tokio::time::sleep(RETRY_AFTER).await;
    }
}

/// While nothing listens, the system may pick the same port for our end, and that connects.
fn is_connected_to_itself(stream: &TcpStream) -> bool {
    match (stream.local_addr(), stream.peer_addr()) {
        (Ok(local), Ok(peer)) => local == peer,
        _ => true,
    }
}
