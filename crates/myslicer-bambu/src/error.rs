use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("{0}")]
    Message(String),
    #[error("{message}: {source}")]
    Io {
        message: String,
        #[source]
        source: std::io::Error,
    },
}

impl ProtocolError {
    pub fn is_timeout(&self) -> bool {
        match self {
            Self::Io { source, .. } => matches!(
                source.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ),
            Self::Message(_) => false,
        }
    }
}

impl ProtocolError {
    pub fn io(message: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            message: message.into(),
            source,
        }
    }
}
