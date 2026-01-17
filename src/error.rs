use thiserror::Error;

#[derive(Error, Debug)]
pub enum GustError {
    #[error("Build directory not found: {0}")]
    BuildDirNotFound(String),

    #[error("Failed to read file: {path}")]
    FileReadError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to write file: {path}")]
    FileWriteError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("No CSS file found to inject styles into")]
    NoCssFileFound,

    #[error("Invalid regex pattern: {0}")]
    InvalidRegex(String),

    #[error("Failed to parse file: {0}")]
    ParseError(String),
}
