//! File access and change detection. The only crate that touches `std::fs`.
//! No handle stays open: files are read fully, then closed (REQ-LIV-10).
mod components;
mod fs;
mod ghostscript;
mod settings;
mod watcher;

pub use components::{engine_exe, recover, tessdata_dir, FsComponents};
pub use fs::{
    atomic_write, existing_file, file_names, path_exists, remove_file, strip_traineddata,
    synctex_file, traineddata_langs, FsSource,
};
pub use ghostscript::{ghostscript, ghostscript_pdfa};
pub use settings::JsonSettings;
pub use watcher::{looks_like_pdf, FileWatch};
