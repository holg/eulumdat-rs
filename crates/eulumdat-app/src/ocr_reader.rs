//! The text recognition for a screen that reads text (a chart picture, a
//! plan picture): its files are assets of the app ([`OCR_FILES`], 21 MB)
//! that the shell brings when they are first asked for
//! ([`Effect::Fetch`]); a job makes the reader of them, and the screen keeps
//! it for the next reading.

use std::sync::Arc;

use eulumdat_digitize::ocr::Ocr;

use crate::ui::{Cx, Effect};

/// The text recognition's files: the detection and the recognition network
/// and the dictionary. A screen asks its shell for them by these paths.
pub const OCR_FILES: [&str; 3] = ["ocr/det.onnx", "ocr/rec.onnx", "ocr/dict.txt"];

/// The recognition's files as the shell brings them, then the reader made
/// of them.
#[derive(Clone, Default)]
pub struct OcrReader {
    files: [Option<Arc<Vec<u8>>>; 3],
    made: Option<Arc<Ocr>>,
    /// The files were asked for.
    asked: bool,
}

/// What a job makes the reader of.
pub enum OcrSource {
    Made(Arc<Ocr>),
    Files([Arc<Vec<u8>>; 3]),
}

impl OcrSource {
    /// The reader (made of the files when it was not made yet: inside a
    /// job, it takes a moment).
    pub fn make(self) -> Result<Arc<Ocr>, String> {
        match self {
            Self::Made(reader) => Ok(reader),
            Self::Files([det, rec, dict]) => {
                let dict = String::from_utf8_lossy(&dict).into_owned();
                Ok(Arc::new(Ocr::new(det.to_vec(), rec.to_vec(), &dict)?))
            }
        }
    }

    /// The reader still has to be made of its files.
    pub fn needs_making(&self) -> bool {
        matches!(self, Self::Files(_))
    }
}

impl OcrReader {
    /// The reader or its files, for a job; `None` when the files are not
    /// all here: the shell is asked for them (once) and the reading waits
    /// for [`OcrReader::take`] to say they are.
    pub fn source<M>(&mut self, cx: &mut Cx<'_, M>) -> Option<OcrSource> {
        if let Some(reader) = &self.made {
            return Some(OcrSource::Made(reader.clone()));
        }
        if let [Some(det), Some(rec), Some(dict)] = &self.files {
            return Some(OcrSource::Files([det.clone(), rec.clone(), dict.clone()]));
        }
        if !self.asked {
            self.asked = true;
            for file in OCR_FILES {
                cx.effect(Effect::Fetch {
                    id: file.into(),
                    url: file.into(),
                });
            }
        }
        None
    }

    /// A file the shell brought. `None`: not one of the recognition's;
    /// `Some(Ok(all))`: kept (`all`: every file is here now);
    /// `Some(Err(why))`: the shell has none (asked again next time).
    pub fn take(&mut self, name: &str, bytes: Vec<u8>) -> Option<Result<bool, String>> {
        let i = OCR_FILES.iter().position(|f| *f == name)?;
        if bytes.is_empty() {
            self.asked = false;
            self.files = Default::default();
            return Some(Err(format!("{name} is missing")));
        }
        self.files[i] = Some(Arc::new(bytes));
        Some(Ok(self.files.iter().all(Option::is_some)))
    }

    /// The reader a job made: kept for the next reading, its files let go.
    pub fn keep(&mut self, reader: Arc<Ocr>) {
        self.made = Some(reader);
        self.files = Default::default();
    }

    /// The reader is made (no files to wait for).
    pub fn is_made(&self) -> bool {
        self.made.is_some()
    }
}
