use crate::security::*;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use std::{fs::File, io::Read, path::Path};

pub struct Document {
    pub(crate) pdf: Pdf,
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
        let file = File::open(path)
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
        let mut data = Vec::with_capacity(meta.len() as usize);
        file.take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|_| OpenError::Failed("Could not read the file."))?;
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
            return Err(OpenError::Failed("This PDF exceeds the 20,000 page limit."));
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
        Ok(Self { pdf, sizes })
    }
}
