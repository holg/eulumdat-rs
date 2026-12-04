//! Typst World implementation for compiling documents.
//!
//! This module is only available when the `compile` feature is enabled.

#![cfg(feature = "compile")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};

/// A minimal Typst world for compiling documents from memory.
pub struct MemoryWorld {
    /// The main source file.
    main: Source,
    /// Additional source files.
    sources: HashMap<FileId, Source>,
    /// The standard library.
    library: LazyHash<Library>,
    /// The fonts (shared by every compile in this process).
    fonts: Arc<FontStore>,
}

impl MemoryWorld {
    /// Create a new world with the given main source content.
    pub fn new(content: &str) -> Self {
        let main_id = FileId::new(None, typst::syntax::VirtualPath::new("main.typ"));
        let main = Source::new(main_id, content.to_string());
        Self {
            main,
            sources: HashMap::new(),
            library: LazyHash::new(Library::default()),
            fonts: font_store(),
        }
    }
}

impl typst::World for MemoryWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else if let Some(source) = self.sources.get(&id) {
            Ok(source.clone())
        } else {
            Err(FileError::NotFound(PathBuf::new()))
        }
    }

    fn file(&self, _id: FileId) -> FileResult<Bytes> {
        // For SVG images embedded directly in source, we don't need file access
        Err(FileError::NotFound(PathBuf::new()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        let now = chrono::Local::now();
        Datetime::from_ymd(
            now.format("%Y").to_string().parse().ok()?,
            now.format("%m").to_string().parse().ok()?,
            now.format("%d").to_string().parse().ok()?,
        )
    }
}

// ---------------------------------------------------------------- fonts
//
// The book lists every font the reports may use; a font file is opened only
// when a document needs one of its faces. Files are memory-mapped and kept
// mapped (clean pages the system can drop, which matters on iPhone / iPad
// where a few hundred MB of fonts read into memory would end the app).
// Order: Typst's own fonts (Libertinus, New Computer Modern, DejaVu Sans
// Mono; built in), the folders the app added (bundled fonts, e.g. Noto for
// CJK), then the system's fonts.

/// Where a face of the book comes from.
enum FontSource {
    Static(&'static [u8]),
    File(PathBuf),
}

struct FontSlot {
    source: FontSource,
    index: u32,
    font: OnceLock<Option<Font>>,
}

/// The fonts of all compiles in this process.
pub struct FontStore {
    book: LazyHash<FontBook>,
    slots: Vec<FontSlot>,
}

impl FontStore {
    fn scan(dirs: &[PathBuf]) -> Self {
        let mut book = FontBook::new();
        let mut slots = Vec::new();
        for data in typst_assets::fonts() {
            for (index, info) in typst::text::FontInfo::iter(data).enumerate() {
                book.push(info);
                slots.push(FontSlot {
                    source: FontSource::Static(data),
                    index: index as u32,
                    font: OnceLock::new(),
                });
            }
        }
        let mut files = Vec::new();
        for dir in dirs {
            font_files(dir, &mut files, 0);
        }
        for path in files {
            let Some(data) = mapped(&path) else { continue };
            for (index, info) in typst::text::FontInfo::iter(data).enumerate() {
                book.push(info);
                slots.push(FontSlot {
                    source: FontSource::File(path.clone()),
                    index: index as u32,
                    font: OnceLock::new(),
                });
            }
        }
        Self {
            book: LazyHash::new(book),
            slots,
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        let slot = self.slots.get(index)?;
        slot.font
            .get_or_init(|| {
                let data = match &slot.source {
                    FontSource::Static(d) => d,
                    FontSource::File(p) => mapped(p)?,
                };
                Font::new(Bytes::new(data), slot.index)
            })
            .clone()
    }

    /// Faces in the book.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// No faces at all.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Faces opened so far.
    pub fn loaded(&self) -> usize {
        self.slots.iter().filter(|s| s.font.get().is_some()).count()
    }
}

/// A font file mapped once for the life of the process.
fn mapped(path: &Path) -> Option<&'static [u8]> {
    static MAPS: OnceLock<Mutex<HashMap<PathBuf, &'static [u8]>>> = OnceLock::new();
    let maps = MAPS.get_or_init(Default::default);
    let mut maps = maps.lock().ok()?;
    if let Some(d) = maps.get(path) {
        return Some(d);
    }
    let file = std::fs::File::open(path).ok()?;
    // SAFETY: font files are not changed while the app runs (system fonts,
    // the app's own bundle); the map is kept for the process' life.
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    let data: &'static [u8] = Box::leak(Box::new(map));
    maps.insert(path.to_path_buf(), data);
    Some(data)
}

fn font_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if depth < 4 {
                font_files(&path, out, depth + 1);
            }
        } else if let Some(ext) = path.extension() {
            let ext = ext.to_string_lossy().to_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                out.push(path);
            }
        }
    }
}

fn extra_dirs() -> &'static Mutex<Vec<PathBuf>> {
    static DIRS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    DIRS.get_or_init(Default::default)
}

fn store_cell() -> &'static Mutex<Option<Arc<FontStore>>> {
    static STORE: OnceLock<Mutex<Option<Arc<FontStore>>>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// Fonts in `dir` (and its folders) join the reports' fonts, before the
/// system's. For the apps' bundled fonts; call before the first report.
pub fn add_font_dir(dir: impl Into<PathBuf>) {
    let dir = dir.into();
    let mut dirs = extra_dirs().lock().unwrap();
    if !dirs.contains(&dir) {
        dirs.push(dir);
        // scanned again on the next compile
        *store_cell().lock().unwrap() = None;
    }
}

/// The fonts, scanned on first use.
pub fn font_store() -> Arc<FontStore> {
    let mut cell = store_cell().lock().unwrap();
    if let Some(s) = cell.as_ref() {
        return s.clone();
    }
    let mut dirs = extra_dirs().lock().unwrap().clone();
    dirs.extend(get_system_font_paths());
    let store = Arc::new(FontStore::scan(&dirs));
    *cell = Some(store.clone());
    store
}

fn get_system_font_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from("/System/Library/Fonts"));
        paths.push(PathBuf::from("/Library/Fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            paths.push(PathBuf::from(home).join("Library/Fonts"));
        }
    }

    // iOS / iPadOS: the system fonts are readable from the sandbox
    #[cfg(target_os = "ios")]
    {
        paths.push(PathBuf::from("/System/Library/Fonts"));
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        paths.push(PathBuf::from("/usr/share/fonts"));
        paths.push(PathBuf::from("/usr/local/share/fonts"));
        paths.push(PathBuf::from("/system/fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            paths.push(home.join(".fonts"));
            paths.push(home.join(".local/share/fonts"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(windir) = std::env::var_os("WINDIR") {
            paths.push(PathBuf::from(windir).join("Fonts"));
        }
    }

    paths
}

/// Compile Typst source to PDF bytes.
pub fn compile_to_pdf(source: &str) -> Result<Vec<u8>, crate::error::ReportError> {
    let world = MemoryWorld::new(source);

    // Compile the document
    let result = typst::compile::<typst::layout::PagedDocument>(&world);

    let document = result.output.map_err(diagnostics)?;

    // Export to PDF
    let pdf_bytes =
        typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default()).map_err(diagnostics)?;

    Ok(pdf_bytes)
}

/// Typst's errors as one line each: the message and the source line.
fn diagnostics(
    errors: typst::ecow::EcoVec<typst::diag::SourceDiagnostic>,
) -> crate::error::ReportError {
    let lines: Vec<String> = errors.iter().map(|e| e.message.to_string()).collect();
    crate::error::ReportError::Compile(lines.join("; "))
}
