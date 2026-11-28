//! pdfium adapter. One actor thread owns `Pdfium` and every loaded document.
use annowltate_domain::{Bitmap, DocId, DocInfo, DomainError, PageSize, PdfEngine, Result};
use pdfium_render::prelude::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

type Reply<T> = Sender<Result<T>>;

enum Msg {
    Open {
        id: DocId,
        rev: u32,
        name: String,
        bytes: Arc<[u8]>,
        reply: Reply<DocInfo>,
    },
    Render {
        id: DocId,
        page: u32,
        scale: f32,
        reply: Reply<Bitmap>,
    },
    Close {
        id: DocId,
    },
}

pub struct PdfiumEngine {
    tx: Mutex<Sender<Msg>>,
}

impl PdfiumEngine {
    /// `lib_dir` holds the pdfium shared library.
    pub fn new(lib_dir: &Path) -> std::result::Result<Self, String> {
        let lib = Pdfium::pdfium_platform_library_name_at_path(lib_dir);
        let bindings = Pdfium::bind_to_library(lib).map_err(|e| e.to_string())?;
        let (tx, rx) = channel::<Msg>();
        thread::Builder::new()
            .name("pdfium-actor".into())
            .spawn(move || {
                let pdfium = Pdfium::new(bindings);
                let mut docs: HashMap<DocId, PdfDocument<'_>> = HashMap::new();
                for msg in rx {
                    match msg {
                        Msg::Open {
                            id,
                            rev,
                            name,
                            bytes,
                            reply,
                        } => {
                            let _ = reply.send(open(&pdfium, &mut docs, id, rev, &name, bytes));
                        }
                        Msg::Render {
                            id,
                            page,
                            scale,
                            reply,
                        } => {
                            let _ = reply.send(render(&docs, id, page, scale));
                        }
                        Msg::Close { id } => {
                            docs.remove(&id);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { tx: Mutex::new(tx) })
    }

    fn call<T>(&self, make: impl FnOnce(Reply<T>) -> Msg) -> Result<T> {
        let (reply, rx) = channel();
        self.tx
            .lock()
            .unwrap()
            .send(make(reply))
            .map_err(|_| DomainError::PdfInvalid("actor stopped".into()))?;
        rx.recv()
            .map_err(|_| DomainError::PdfInvalid("actor stopped".into()))?
    }
}

fn open<'a>(
    pdfium: &'a Pdfium,
    docs: &mut HashMap<DocId, PdfDocument<'a>>,
    id: DocId,
    rev: u32,
    name: &str,
    bytes: Arc<[u8]>,
) -> Result<DocInfo> {
    let doc = pdfium
        .load_pdf_from_byte_vec(bytes.to_vec(), None)
        .map_err(|e| match e {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                DomainError::PasswordRequired
            }
            e => DomainError::PdfInvalid(e.to_string()),
        })?;
    let pages = doc
        .pages()
        .iter()
        .map(|p| PageSize {
            width: p.width().value,
            height: p.height().value,
        })
        .collect();
    let title = doc
        .metadata()
        .get(PdfDocumentMetadataTagType::Title)
        .map(|t| t.value().to_string())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| name.to_string());
    docs.insert(id, doc);
    Ok(DocInfo {
        id,
        rev,
        title,
        pages,
    })
}

fn render(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    scale: f32,
) -> Result<Bitmap> {
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let page = doc
        .pages()
        .get(i32::try_from(page).map_err(|_| DomainError::PageOutOfRange)?)
        .map_err(|_| DomainError::PageOutOfRange)?;
    let bmp = page
        .render_with_config(
            &PdfRenderConfig::new()
                .scale_page_by_factor(scale)
                .set_format(PdfBitmapFormat::BGRA)
                .render_form_data(true),
        )
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    Ok(Bitmap {
        width: bmp.width() as u32,
        height: bmp.height() as u32,
        rgba: bmp.as_rgba_bytes(),
    })
}

impl PdfEngine for PdfiumEngine {
    fn open(&self, id: DocId, rev: u32, name: &str, bytes: Arc<[u8]>) -> Result<DocInfo> {
        self.call(|reply| Msg::Open {
            id,
            rev,
            name: name.to_string(),
            bytes,
            reply,
        })
    }
    fn render(&self, id: DocId, page: u32, scale: f32) -> Result<Bitmap> {
        self.call(|reply| Msg::Render {
            id,
            page,
            scale,
            reply,
        })
    }
    fn close(&self, id: DocId) {
        let _ = self.tx.lock().unwrap().send(Msg::Close { id });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_renders_fixture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lib_dir = root.join("vendor/pdfium/current");
        let engine = PdfiumEngine::new(&lib_dir).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let info = engine
            .open(DocId(1), 0, "multipage.pdf", bytes.into())
            .unwrap();
        assert!(info.pages.len() > 1);
        let bmp = engine.render(DocId(1), 0, 1.0).unwrap();
        assert_eq!(bmp.rgba.len(), (bmp.width * bmp.height * 4) as usize);
        assert!(bmp.rgba.iter().any(|&b| b != 255), "page not blank");
        assert!(matches!(
            engine.render(DocId(1), 999, 1.0),
            Err(DomainError::PageOutOfRange)
        ));
        assert!(matches!(
            engine.open(DocId(2), 0, "x", b"not a pdf".to_vec().into()),
            Err(DomainError::PdfInvalid(_))
        ));
    }
}
