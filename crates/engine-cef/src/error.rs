use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    /// CEF gives a number and writes the details to its own log.
    #[error("CEF did not start (code {0})")]
    Start(i32),
    #[error(
        "the loaded CEF library does not support the API version {0} this program was built for"
    )]
    Version(i32),
    #[error("the CEF framework is missing in the application bundle")]
    Framework,
    #[error("the folder of the profiles cannot be written: {0}")]
    Folder(#[source] std::io::Error),
    #[error("the files of protected profiles cannot be used: {0}")]
    Protection(#[source] std::io::Error),
}
