//! `api healthcheck`: sonda para el healthcheck del contenedor.
//!
//! La imagen de producción no lleva `curl` ni `wget` (menos superficie de ataque):
//! el propio binario pide `GET /health/ready` a la API local y termina con código 0
//! solo si responde `200`.

use std::{net::SocketAddr, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const TIMEOUT: Duration = Duration::from_secs(3);

/// Dirección a sondear: la API escucha en `APP_PORT` (por defecto 8080) de esta máquina.
pub fn local_addr(port: Option<&str>) -> Result<SocketAddr, String> {
    let port: u16 =
        port.unwrap_or("8080").parse().map_err(|e| format!("APP_PORT inválido: {e}"))?;
    Ok(SocketAddr::from(([127, 0, 0, 1], port)))
}

/// `Ok` si `GET /health/ready` responde 200 antes de 3 s.
pub async fn probe(addr: SocketAddr) -> Result<(), String> {
    tokio::time::timeout(TIMEOUT, request(addr))
        .await
        .map_err(|_| "sin respuesta en 3 s".to_string())?
}

async fn request(addr: SocketAddr) -> Result<(), String> {
    let mut stream = TcpStream::connect(addr).await.map_err(|e| format!("conexión: {e}"))?;
    stream
        .write_all(b"GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .map_err(|e| format!("envío: {e}"))?;
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).await.map_err(|e| format!("lectura: {e}"))?;
    // "HTTP/1.1 200"
    if &head[9..12] == b"200" {
        Ok(())
    } else {
        Err(format!("estado {}", String::from_utf8_lossy(&head[9..12])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    async fn fake_server(reply: &'static [u8]) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let n = socket.read(&mut buf).await.unwrap();
            assert!(buf[..n].starts_with(b"GET /health/ready HTTP/1.1\r\n"));
            socket.write_all(reply).await.unwrap();
        });
        addr
    }

    #[tokio::test]
    async fn ok_only_when_ready_answers_200() {
        let addr = fake_server(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n").await;
        assert_eq!(probe(addr).await, Ok(()));

        let addr = fake_server(b"HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
        assert_eq!(probe(addr).await, Err("estado 503".into()));
    }

    #[tokio::test]
    async fn fails_when_nothing_listens() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        assert!(probe(addr).await.is_err());
    }

    #[test]
    fn port_defaults_to_8080() {
        assert_eq!(local_addr(None).unwrap().port(), 8080);
        assert_eq!(local_addr(Some("9000")).unwrap().port(), 9000);
        assert!(local_addr(Some("x")).is_err());
    }
}
