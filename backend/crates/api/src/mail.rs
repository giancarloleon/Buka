//! Envío de correo electrónico.
//!
//! `Smtp` se usa en desarrollo (Mailpit) y producción (proveedor SMTP).
//! `Memory` guarda los mensajes en memoria para que los tests los inspeccionen;
//! `Unavailable` falla siempre (tests de reintentos).

use std::sync::{Arc, Mutex};

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};

use crate::config::{SmtpConfig, SmtpTls};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub text: String,
}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error("dirección inválida: {0}")]
    Address(#[from] lettre::address::AddressError),
    #[error("mensaje inválido: {0}")]
    Message(#[from] lettre::error::Error),
    #[error("error SMTP: {0}")]
    Smtp(#[from] lettre::transport::smtp::Error),
    #[error("servidor de correo no disponible")]
    Unavailable,
}

pub type MemoryOutbox = Arc<Mutex<Vec<Email>>>;

#[derive(Clone)]
pub enum Mailer {
    // En `Arc`: el transporte es grande y el enum se clona en cada envío.
    Smtp {
        transport: Arc<AsyncSmtpTransport<Tokio1Executor>>,
        from: Mailbox,
    },
    Memory(MemoryOutbox),
    /// Simula un servidor de correo caído.
    Unavailable,
}

impl Mailer {
    pub fn smtp(config: &SmtpConfig) -> Result<Self, MailError> {
        let mut builder = match config.tls {
            SmtpTls::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
            SmtpTls::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?
            }
            SmtpTls::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?,
        }
        .port(config.port);

        if let (Some(user), Some(pass)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }

        Ok(Self::Smtp { transport: Arc::new(builder.build()), from: config.from.parse()? })
    }

    /// Mailer en memoria (tests). Devuelve también la bandeja para inspeccionarla.
    pub fn memory() -> (Self, MemoryOutbox) {
        let outbox = MemoryOutbox::default();
        (Self::Memory(outbox.clone()), outbox)
    }

    pub async fn send(&self, email: Email) -> Result<(), MailError> {
        match self {
            Self::Smtp { transport, from } => {
                let message = Message::builder()
                    .from(from.clone())
                    .to(email.to.parse()?)
                    .subject(email.subject)
                    .header(ContentType::TEXT_PLAIN)
                    .body(email.text)?;
                transport.send(message).await?;
            }
            Self::Memory(outbox) => {
                // Un mutex envenenado solo puede venir de un panic en otro test.
                if let Ok(mut out) = outbox.lock() {
                    out.push(email);
                }
            }
            Self::Unavailable => return Err(MailError::Unavailable),
        }
        Ok(())
    }

    /// Envía en segundo plano: la respuesta HTTP no espera al servidor SMTP y
    /// su tiempo no revela si el destinatario existe. Los fallos se registran.
    pub fn send_in_background(&self, email: Email) {
        let mailer = self.clone();
        tokio::spawn(async move {
            if let Err(e) = mailer.send(email).await {
                tracing::error!(error = %e, "no se pudo enviar el correo");
            }
        });
    }
}
