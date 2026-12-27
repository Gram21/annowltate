#[derive(Debug, PartialEq, thiserror::Error)]
pub enum DomainError {
    #[error("{}", self.code())]
    FileUnreadable(String),
    #[error("{}", self.code())]
    PdfInvalid(String),
    #[error("{}", self.code())]
    PasswordRequired,
    #[error("{}", self.code())]
    UnknownDoc,
    #[error("{}", self.code())]
    PageOutOfRange,
    #[error("{}", self.code())]
    PdfaBlocked(String),
    #[error("{}", self.code())]
    SyncTexInvalid(String),
    #[error("{}", self.code())]
    PathNotAuthorized,
    #[error("{}", self.code())]
    OcrNotInstalled,
    #[error("{}", self.code())]
    OcrLanguageMissing,
    #[error("{}", self.code())]
    OcrTimeout,
    #[error("{}", self.code())]
    OcrCancelled,
    #[error("{}", self.code())]
    OcrFailed(String),
    #[error("{}", self.code())]
    ComponentUrlNotAllowed,
    #[error("{}", self.code())]
    ComponentUnavailable,
    #[error("{}", self.code())]
    ComponentHashMismatch,
    #[error("{}", self.code())]
    ComponentUnsafeArchive(String),
    #[error("{}", self.code())]
    ComponentTooLarge,
    #[error("{}", self.code())]
    ComponentDownload(String),
    #[error("{}", self.code())]
    ComponentCancelled,
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileUnreadable(_) => "file.unreadable",
            Self::PdfInvalid(_) => "pdf.invalid",
            Self::PasswordRequired => "pdf.password_required",
            Self::UnknownDoc => "doc.unknown",
            Self::PageOutOfRange => "page.out_of_range",
            Self::PdfaBlocked(_) => "pdfa.blocked",
            Self::SyncTexInvalid(_) => "synctex.invalid",
            Self::PathNotAuthorized => "file.not_authorized",
            Self::OcrNotInstalled => "ocr.not_installed",
            Self::OcrLanguageMissing => "ocr.language_missing",
            Self::OcrTimeout => "ocr.timeout",
            Self::OcrCancelled => "ocr.cancelled",
            Self::OcrFailed(_) => "ocr.failed",
            Self::ComponentUrlNotAllowed => "component.url_not_allowed",
            Self::ComponentUnavailable => "component.unavailable",
            Self::ComponentHashMismatch => "component.hash_mismatch",
            Self::ComponentUnsafeArchive(_) => "component.unsafe_archive",
            Self::ComponentTooLarge => "component.too_large",
            Self::ComponentDownload(_) => "component.download_failed",
            Self::ComponentCancelled => "component.cancelled",
        }
    }
}

pub type Result<T> = std::result::Result<T, DomainError>;

#[cfg(test)]
mod error_code_tests {
    use super::*;

    /// REQ-VIW-80
    #[test]
    fn unreadable_file_code_is_stable_for_the_viewer() {
        assert_eq!(
            DomainError::FileUnreadable(String::new()).code(),
            "file.unreadable"
        );
    }

    #[test]
    fn every_error_code_is_namespace_dot_snake_case() {
        let pattern = regex::Regex::new(r"^[a-z]+\.[a-z]+(_[a-z]+)*$").unwrap();
        let all = [
            DomainError::FileUnreadable(String::new()),
            DomainError::PdfInvalid(String::new()),
            DomainError::PasswordRequired,
            DomainError::UnknownDoc,
            DomainError::PageOutOfRange,
            DomainError::PdfaBlocked(String::new()),
            DomainError::SyncTexInvalid(String::new()),
            DomainError::PathNotAuthorized,
            DomainError::OcrNotInstalled,
            DomainError::OcrLanguageMissing,
            DomainError::OcrTimeout,
            DomainError::OcrCancelled,
            DomainError::OcrFailed(String::new()),
            DomainError::ComponentUrlNotAllowed,
            DomainError::ComponentUnavailable,
            DomainError::ComponentHashMismatch,
            DomainError::ComponentUnsafeArchive(String::new()),
            DomainError::ComponentTooLarge,
            DomainError::ComponentDownload(String::new()),
            DomainError::ComponentCancelled,
        ];
        for error in &all {
            assert!(pattern.is_match(error.code()), "{}", error.code());
            assert_eq!(error.to_string(), error.code());
        }
    }
}
