use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Business(String),

    #[error("{0}")]
    NotFound(String),

    #[error("Terjadi kesalahan pada database")]
    Database(#[from] rusqlite::Error),

    #[error("Terjadi kesalahan saat membaca atau menulis file")]
    Io(#[from] std::io::Error),
}

pub type AppResult<T> = Result<T, AppError>;
