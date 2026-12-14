use crate::security::*;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use std::{fs::File, io::Read, path::Path};

pub struct Document {
    pub(crate) pdf: Pdf,
    pub(crate) checks: Vec<std::sync::OnceLock<bool>>,
    // None reserves space for an invalid page so page numbers stay stable.
    pub sizes: Vec<Option<[f32; 2]>>,
}

#[derive(Debug, PartialEq)]
pub enum OpenError {
    Locked,
    Failed(&'static str),
}

impl Document {
    pub fn open(path: &Path, password: &str) -> Result<Self, OpenError> {
        let mut file = File::open(path)
            .map_err(|_| OpenError::Failed("Check the file location and access permissions."))?;
        let meta = file
            .metadata()
            .map_err(|_| OpenError::Failed("Could not read the file information."))?;
        if !meta.is_file() {
            return Err(OpenError::Failed("Choose a PDF file."));
        }
        if meta.len() > MAX_FILE {
            return Err(OpenError::Failed("This file exceeds the 512 MB limit."));
        }
        let mut data = Vec::new();
        data.try_reserve_exact(meta.len() as usize)
            .map_err(|_| OpenError::Failed("Insufficient memory to open this PDF."))?;
        data.resize(meta.len() as usize, 0);
        file.read_exact(&mut data)
            .map_err(|_| OpenError::Failed("Could not read the file."))?;
        if file.read(&mut [0]).ok() != Some(0) {
            return Err(OpenError::Failed(
                "File changed while opening. Please retry.",
            ));
        }
        Self::parse(data, password)
    }

    pub fn parse(data: Vec<u8>, password: &str) -> Result<Self, OpenError> {
        if data.len() as u64 > MAX_FILE {
            return Err(OpenError::Failed("This file exceeds the 512 MB limit."));
        }
        let pdf = Pdf::new_with_password(data, password).map_err(|err| match err {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => OpenError::Locked,
            LoadPdfError::Decryption(_) => {
                OpenError::Failed("The encryption is invalid or unsupported.")
            }
            LoadPdfError::Invalid => OpenError::Failed("This file is damaged or is not a PDF."),
        })?;
        if pdf.pages().is_empty() {
            return Err(OpenError::Failed("This PDF has no pages."));
        }
        if pdf.pages().len() > MAX_PAGES {
            return Err(OpenError::Failed(TOO_MANY_PAGES));
        }
        let sizes = pdf
            .pages()
            .iter()
            .map(|page| {
                let (w, h) = page.render_dimensions();
                [w, h]
                    .iter()
                    .all(|&v| (1.0..=MAX_PAGE_SIDE).contains(&v))
                    .then_some([w, h])
            })
            .collect();
        let checks = (0..pdf.pages().len()).map(|_| Default::default()).collect();
        Ok(Self { pdf, sizes, checks })
    }
}
