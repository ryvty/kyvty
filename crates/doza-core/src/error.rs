use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("disk error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("bad archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("checksum mismatch: {0}")]
    Hash(String),
    #[error("{0}")]
    Auth(String),
    #[error("two-factor code required")]
    TwoFactorRequired,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn other(s: impl Into<String>) -> Self {
        Error::Other(s.into())
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let code = match self {
            Error::Http(_) => "network",
            Error::Io(_) => "io",
            Error::Json(_) => "json",
            Error::Zip(_) => "zip",
            Error::Hash(_) => "hash",
            Error::Auth(_) => "auth",
            Error::TwoFactorRequired => "2fa",
            Error::NotFound(_) => "not_found",
            Error::Other(_) => "other",
        };
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("Error", 2)?;
        st.serialize_field("code", code)?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

pub type Result<T> = std::result::Result<T, Error>;
