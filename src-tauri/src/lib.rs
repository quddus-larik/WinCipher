// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
mod converter;
mod registry;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::ImageFormat;
use pdfium_render::prelude::{PdfRenderConfig, Pdfium};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
struct ConversionState {
    files: Mutex<HashMap<String, StoredFile>>,
}

#[derive(Default)]
struct PdfState {
    documents: Mutex<HashMap<String, StoredPdf>>,
    context_targets: Mutex<HashMap<String, ContextPdfTarget>>,
}

#[derive(Clone)]
struct StoredFile {
    file_name: String,
    bytes: Arc<[u8]>,
}

#[derive(Clone)]
struct StoredPdf {
    file_name: String,
    bytes: Arc<[u8]>,
}

#[derive(Clone)]
struct ContextPdfTarget {
    file_path: PathBuf,
    output_dir: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvertedFile {
    id: String,
    file_name: String,
    size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfDocumentInfo {
    token: String,
    file_name: String,
    page_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfPagePreview {
    page_number: usize,
    data: String,
}

static PDF_TOKEN_COUNTER: AtomicU64 = AtomicU64::new(0);
static PDFIUM_LIBRARY_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

fn next_pdf_token() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let counter = PDF_TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed);

    format!("pdf-{timestamp}-{counter}")
}

fn resolve_pdfium_library_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    let mut directories = Vec::with_capacity(5);

    if let Ok(resource_dir) = app.path().resource_dir() {
        directories.push(resource_dir.join("resources"));
        directories.push(resource_dir);
    }

    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            directories.push(parent.join("resources"));
            directories.push(parent.to_path_buf());
        }
    }

    directories.push(PathBuf::from("."));

    for directory in directories {
        let library_path = Pdfium::pdfium_platform_library_name_at_path(&directory);

        if library_path.exists() {
            return Some(library_path);
        }
    }

    None
}

fn create_pdfium(app: &tauri::AppHandle) -> Result<Pdfium, String> {
    if let Some(library_path) = PDFIUM_LIBRARY_PATH.get_or_init(|| resolve_pdfium_library_path(app))
    {
        if let Ok(bindings) = Pdfium::bind_to_library(library_path) {
            return Ok(Pdfium::new(bindings));
        }
    }

    Pdfium::bind_to_system_library().map(Pdfium::new).map_err(|error| {
        format!(
            "PDFium could not be loaded. Make sure pdfium.dll is bundled with WinCipher. {error}"
        )
    })
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(*byte as char);
        } else {
            encoded.push('%');
            encoded.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0').to_ascii_uppercase());
            encoded.push(char::from_digit((byte & 0x0f) as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }

    encoded
}

#[tauri::command]
fn enable_context_menu() -> Result<(), String> {
    registry::register_context_menus()
}

#[tauri::command]
fn disable_context_menu() -> Result<(), String> {
    registry::unregister_context_menus()
}

#[tauri::command]
async fn convert_image(
    state: tauri::State<'_, ConversionState>,
    id: String,
    file_name: String,
    target_format: String,
    data: String,
) -> Result<ConvertedFile, String> {
    let extension = Path::new(&file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if extension.eq_ignore_ascii_case("heic") || extension.eq_ignore_ascii_case("heif") {
        return Err(
            "HEIC/HEIF images are not supported by the image converter yet. Convert them to JPG or PNG first."
                .to_string(),
        );
    }

    let target = converter::parse_image_target(&target_format)?;
    let output_name = converter::output_file_name(&file_name, target.extension());
    let source_name = file_name.clone();

    let bytes = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let input = STANDARD
            .decode(data)
            .map_err(|error| format!("Could not read image data: {error}"))?;
        converter::convert_image_bytes(&source_name, &input, target)
    })
    .await
    .map_err(|error| error.to_string())??;

    let size = bytes.len() as u64;

    state
        .files
        .lock()
        .map_err(|_| "The conversion store is unavailable.".to_string())?
        .insert(
            id.clone(),
            StoredFile {
                file_name: output_name.clone(),
                bytes: Arc::from(bytes),
            },
        );

    Ok(ConvertedFile {
        id,
        file_name: output_name,
        size,
    })
}

#[tauri::command]
async fn convert_audio(
    state: tauri::State<'_, ConversionState>,
    id: String,
    file_name: String,
    target_format: String,
    data: String,
) -> Result<ConvertedFile, String> {
    let target = converter::parse_audio_target(&target_format)?;
    let output_name = converter::output_file_name(&file_name, target.extension());

    let bytes = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let input = STANDARD
            .decode(data)
            .map_err(|error| format!("Could not read the audio data: {error}"))?;
        converter::convert_audio_bytes(&file_name, input, target)
    })
    .await
    .map_err(|error| error.to_string())??;

    let size = bytes.len() as u64;

    state
        .files
        .lock()
        .map_err(|_| "The conversion store is unavailable.".to_string())?
        .insert(
            id.clone(),
            StoredFile {
                file_name: output_name.clone(),
                bytes: Arc::from(bytes),
            },
        );

    Ok(ConvertedFile {
        id,
        file_name: output_name,
        size,
    })
}

#[tauri::command]
async fn convert_document(
    state: tauri::State<'_, ConversionState>,
    id: String,
    file_name: String,
    target_format: String,
    data: String,
) -> Result<ConvertedFile, String> {
    let extension = Path::new(&file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if !converter::is_supported_document_extension(extension) {
        return Err(
            "Only DOC, DOCX, TXT, Markdown, and HTML documents can be converted.".to_string(),
        );
    }

    let target = converter::parse_document_target(&target_format)?;
    let output_name = converter::output_file_name(&file_name, target.extension());
    let source_name = file_name.clone();

    let bytes = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let input = STANDARD
            .decode(data)
            .map_err(|error| format!("Could not read the document data: {error}"))?;
        converter::convert_document_bytes(&source_name, &input, target)
    })
    .await
    .map_err(|error| error.to_string())??;

    let size = bytes.len() as u64;

    state
        .files
        .lock()
        .map_err(|_| "The conversion store is unavailable.".to_string())?
        .insert(
            id.clone(),
            StoredFile {
                file_name: output_name.clone(),
                bytes: Arc::from(bytes),
            },
        );

    Ok(ConvertedFile {
        id,
        file_name: output_name,
        size,
    })
}

#[tauri::command]
async fn prepare_pdf(
    app: tauri::AppHandle,
    state: tauri::State<'_, PdfState>,
    file_name: String,
    data: String,
) -> Result<PdfDocumentInfo, String> {
    let extension = Path::new(&file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if !extension.eq_ignore_ascii_case("pdf") {
        return Err("Only PDF files can be prepared for conversion.".to_string());
    }

    let token = next_pdf_token();
    let app_handle = app.clone();

    let (bytes, page_count) =
        tauri::async_runtime::spawn_blocking(move || -> Result<(Vec<u8>, usize), String> {
            let bytes = STANDARD
                .decode(data)
                .map_err(|error| format!("Could not read the PDF data: {error}"))?;
            let pdfium = create_pdfium(&app_handle)?;
            let page_count = {
                let document = pdfium
                    .load_pdf_from_byte_slice(&bytes, None)
                    .map_err(|error| format!("Could not open the PDF: {error}"))?;
                usize::from(document.pages().len())
            };

            Ok((bytes, page_count))
        })
        .await
        .map_err(|error| error.to_string())??;

    state
        .documents
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .insert(
            token.clone(),
            StoredPdf {
                file_name: file_name.clone(),
                bytes: Arc::from(bytes),
            },
        );

    Ok(PdfDocumentInfo {
        token,
        file_name,
        page_count,
    })
}

fn load_stored_pdf_for_token(
    state: &PdfState,
    token: &str,
) -> Result<EitherPdfSource, String> {
    if let Some(stored) = state
        .documents
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .get(token)
        .cloned()
    {
        return Ok(EitherPdfSource::Loaded(stored));
    }

    if let Some(target) = state
        .context_targets
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .get(token)
        .cloned()
    {
        return Ok(EitherPdfSource::FromDisk(target.file_path));
    }

    Err("The PDF could not be found. Please try again.".to_string())
}

enum EitherPdfSource {
    Loaded(StoredPdf),
    FromDisk(PathBuf),
}

#[tauri::command]
async fn get_pdf_page_previews(
    app: tauri::AppHandle,
    state: tauri::State<'_, PdfState>,
    token: String,
) -> Result<Vec<PdfPagePreview>, String> {
    let source = load_stored_pdf_for_token(&state, &token)?;
    let app_handle = app.clone();

    let (loaded_from_disk, previews) = tauri::async_runtime::spawn_blocking(
        move || -> Result<(Option<StoredPdf>, Vec<PdfPagePreview>), String> {
            let (stored, newly_loaded) = match source {
                EitherPdfSource::Loaded(stored) => (stored, None),
                EitherPdfSource::FromDisk(path) => {
                    let bytes = std::fs::read(&path)
                        .map_err(|error| format!("Could not read the PDF file: {error}"))?;
                    let file_name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("document.pdf")
                        .to_string();
                    let stored = StoredPdf {
                        file_name,
                        bytes: Arc::from(bytes),
                    };
                    (stored.clone(), Some(stored))
                }
            };

            let pdfium = create_pdfium(&app_handle)?;
            let document = pdfium
                .load_pdf_from_byte_slice(&stored.bytes, None)
                .map_err(|error| format!("Could not open the PDF: {error}"))?;
            let config = PdfRenderConfig::new()
                .set_target_width(320)
                .set_maximum_height(320);
            let pages = document.pages();
            let mut previews = Vec::with_capacity(usize::from(pages.len()));

            for (index, page) in pages.iter().enumerate() {
                let image = page
                    .render_with_config(&config)
                    .map_err(|error| format!("Could not render PDF page {}: {error}", index + 1))?
                    .as_image();
                let bytes = converter::encode_image(image, ImageFormat::Jpeg)?;

                previews.push(PdfPagePreview {
                    page_number: index + 1,
                    data: STANDARD.encode(bytes),
                });
            }

            Ok((newly_loaded, previews))
        },
    )
    .await
    .map_err(|error| error.to_string())??;

    if let Some(stored) = loaded_from_disk {
        state
            .documents
            .lock()
            .map_err(|_| "The PDF store is unavailable.".to_string())?
            .insert(token, stored);
    }

    Ok(previews)
}

fn render_selected_pdf_pages(
    app_handle: &tauri::AppHandle,
    file_name: &str,
    bytes: &[u8],
    image_format: ImageFormat,
    extension: &str,
    pages: &[usize],
) -> Result<Vec<(usize, String, Vec<u8>)>, String> {
    let pdfium = create_pdfium(app_handle)?;
    let document = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|error| format!("Could not open the PDF: {error}"))?;
    let page_count = document.pages().len();
    let config = PdfRenderConfig::new()
        .set_target_width(2000)
        .set_maximum_height(2000);
    let mut rendered = Vec::with_capacity(pages.len());

    for &page_number in pages {
        if page_number > usize::from(page_count) {
            return Err(format!(
                "Page {page_number} does not exist in this PDF ({page_count} pages)."
            ));
        }

        let page_index = u16::try_from(page_number - 1)
            .map_err(|_| format!("Page {page_number} is outside the supported PDF page range."))?;
        let page = document
            .pages()
            .get(page_index)
            .map_err(|error| format!("Could not open PDF page {page_number}: {error}"))?;
        let image = page
            .render_with_config(&config)
            .map_err(|error| format!("Could not render PDF page {page_number}: {error}"))?
            .as_image();
        let output = converter::encode_image(image, image_format)?;
        let output_name = converter::pdf_page_output_name(file_name, page_number, extension);

        rendered.push((page_number, output_name, output));
    }

    Ok(rendered)
}

#[tauri::command]
async fn convert_pdf(
    app: tauri::AppHandle,
    state: tauri::State<'_, ConversionState>,
    pdf_state: tauri::State<'_, PdfState>,
    token: String,
    target_format: String,
    pages: Vec<usize>,
    ids: Vec<String>,
) -> Result<Vec<ConvertedFile>, String> {
    if pages.is_empty() {
        return Err("Select at least one PDF page to export.".to_string());
    }

    if ids.len() != pages.len() {
        return Err("The PDF page and output identifiers do not match.".to_string());
    }

    let (image_format, extension) = converter::parse_target_format(&target_format)?;
    let stored = pdf_state
        .documents
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .get(&token)
        .cloned()
        .ok_or_else(|| "The PDF could not be found. Please try again.".to_string())?;

    let mut unique_pages = Vec::with_capacity(pages.len());
    let mut unique_ids = Vec::with_capacity(pages.len());
    let mut seen_pages = HashSet::with_capacity(pages.len());

    for (page_number, id) in pages.into_iter().zip(ids) {
        if page_number == 0 {
            return Err("PDF page numbers start at 1.".to_string());
        }

        if seen_pages.insert(page_number) {
            unique_pages.push(page_number);
            unique_ids.push(id);
        }
    }

    let file_name = stored.file_name;
    let bytes = stored.bytes;
    let app_handle = app.clone();

    let rendered = tauri::async_runtime::spawn_blocking(
        move || -> Result<Vec<(String, String, Vec<u8>)>, String> {
            let pages = render_selected_pdf_pages(
                &app_handle,
                &file_name,
                &bytes,
                image_format,
                extension,
                &unique_pages,
            )?;

            Ok(unique_ids
                .into_iter()
                .zip(pages)
                .map(|(id, (_, output_name, output))| (id, output_name, output))
                .collect())
        },
    )
    .await
    .map_err(|error| error.to_string())??;

    let mut converted = Vec::with_capacity(rendered.len());
    let mut store = state
        .files
        .lock()
        .map_err(|_| "The conversion store is unavailable.".to_string())?;

    for (id, file_name, bytes) in rendered {
        let size = bytes.len() as u64;

        store.insert(
            id.clone(),
            StoredFile {
                file_name: file_name.clone(),
                bytes: Arc::from(bytes),
            },
        );
        converted.push(ConvertedFile {
            id,
            file_name,
            size,
        });
    }

    Ok(converted)
}

fn extract_pdf_text_pages(
    app_handle: &tauri::AppHandle,
    bytes: &[u8],
    selected_pages: Option<&[usize]>,
) -> Result<Vec<(usize, String)>, String> {
    let pdfium = create_pdfium(app_handle)?;
    let document = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|error| format!("Could not open the PDF: {error}"))?;
    let pages = document.pages();
    let total_pages = usize::from(pages.len());
    let mut extracted = Vec::with_capacity(selected_pages.map_or(total_pages, <[usize]>::len));

    if let Some(requested) = selected_pages {
        for &page_number in requested {
            if page_number == 0 || page_number > total_pages {
                return Err(format!(
                    "Page {page_number} does not exist in this PDF ({total_pages} pages)."
                ));
            }

            let page_index = u16::try_from(page_number - 1).map_err(|_| {
                format!("Page {page_number} is outside the supported PDF page range.")
            })?;
            let page = pages
                .get(page_index)
                .map_err(|error| format!("Could not open PDF page {page_number}: {error}"))?;
            let text = page
                .text()
                .map_err(|error| format!("Could not read text from page {page_number}: {error}"))?
                .all();
            extracted.push((page_number, text));
        }
    } else {
        for (index, page) in pages.iter().enumerate() {
            let page_number = index + 1;
            let text = page
                .text()
                .map_err(|error| format!("Could not read text from page {page_number}: {error}"))?
                .all();
            extracted.push((page_number, text));
        }
    }

    Ok(extracted)
}

#[tauri::command]
async fn convert_pdf_to_document(
    app: tauri::AppHandle,
    state: tauri::State<'_, ConversionState>,
    pdf_state: tauri::State<'_, PdfState>,
    id: String,
    file_name: String,
    target_format: String,
    data: Option<String>,
    token: Option<String>,
    pages: Option<Vec<usize>>,
) -> Result<ConvertedFile, String> {
    let target = converter::parse_pdf_document_target(&target_format)?;
    let output_name = converter::output_file_name(&file_name, target.extension());

    let cached_pdf = if let Some(ref pdf_token) = token {
        pdf_state
            .documents
            .lock()
            .map_err(|_| "The PDF store is unavailable.".to_string())?
            .get(pdf_token)
            .cloned()
    } else {
        None
    };

    let selected_pages = pages.and_then(|page_list| {
        if page_list.is_empty() {
            return None;
        }
        let mut unique = Vec::with_capacity(page_list.len());
        let mut seen = HashSet::with_capacity(page_list.len());
        for page_number in page_list {
            if page_number > 0 && seen.insert(page_number) {
                unique.push(page_number);
            }
        }
        unique.sort_unstable();
        if unique.is_empty() { None } else { Some(unique) }
    });

    let app_handle = app.clone();
    let source_name = file_name.clone();

    let bytes = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let pdf_bytes: Arc<[u8]> = match cached_pdf {
            Some(stored) => stored.bytes,
            None => {
                let encoded = data.ok_or_else(|| "PDF data is required.".to_string())?;
                let decoded = STANDARD
                    .decode(encoded)
                    .map_err(|error| format!("Could not read the PDF data: {error}"))?;
                Arc::from(decoded)
            }
        };

        let extracted = extract_pdf_text_pages(&app_handle, &pdf_bytes, selected_pages.as_deref())?;
        converter::format_pdf_pages_as_document(&source_name, &extracted, target)
    })
    .await
    .map_err(|error| error.to_string())??;

    let size = bytes.len() as u64;

    state
        .files
        .lock()
        .map_err(|_| "The conversion store is unavailable.".to_string())?
        .insert(
            id.clone(),
            StoredFile {
                file_name: output_name.clone(),
                bytes: Arc::from(bytes),
            },
        );

    Ok(ConvertedFile {
        id,
        file_name: output_name,
        size,
    })
}

fn convert_pdf_to_document_headless(
    file_path: &Path,
    target: converter::DocumentTargetFormat,
) -> Result<String, String> {
    let bytes = std::fs::read(file_path)
        .map_err(|error| format!("Failed to read PDF file: {error}"))?;
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("document.pdf");

    let mut directories = Vec::with_capacity(4);
    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            directories.push(parent.join("resources"));
            directories.push(parent.to_path_buf());
        }
    }
    directories.push(PathBuf::from("resources"));
    directories.push(PathBuf::from("."));

    let mut pdfium_opt = None;
    for directory in directories {
        let library_path = Pdfium::pdfium_platform_library_name_at_path(&directory);
        if library_path.exists() {
            if let Ok(bindings) = Pdfium::bind_to_library(&library_path) {
                pdfium_opt = Some(Pdfium::new(bindings));
                break;
            }
        }
    }

    let pdfium = match pdfium_opt {
        Some(pdfium) => pdfium,
        None => Pdfium::bind_to_system_library()
            .map(Pdfium::new)
            .map_err(|error| {
                format!(
                    "PDFium could not be loaded. Make sure pdfium.dll is bundled with WinCipher. {error}"
                )
            })?,
    };

    let document = pdfium
        .load_pdf_from_byte_slice(&bytes, None)
        .map_err(|error| format!("Could not open the PDF: {error}"))?;
    let pages = document.pages();
    let mut extracted = Vec::with_capacity(usize::from(pages.len()));

    for (index, page) in pages.iter().enumerate() {
        let page_number = index + 1;
        let text = page
            .text()
            .map_err(|error| format!("Could not read text from page {page_number}: {error}"))?
            .all();
        extracted.push((page_number, text));
    }

    let output_bytes = converter::format_pdf_pages_as_document(file_name, &extracted, target)?;
    let parent = file_path.parent().unwrap_or_else(|| Path::new(""));
    let output_name = converter::output_file_name(file_name, target.extension());
    let output_path = converter::unique_output_path(parent, &output_name);

    std::fs::write(&output_path, &output_bytes)
        .map_err(|error| format!("Failed to write converted file: {error}"))?;

    Ok(output_path.to_string_lossy().into_owned())
}

#[tauri::command]
async fn export_context_pdf_pages(
    app: tauri::AppHandle,
    pdf_state: tauri::State<'_, PdfState>,
    token: String,
    target_format: String,
    pages: Vec<usize>,
) -> Result<Vec<String>, String> {
    if pages.is_empty() {
        return Err("Select at least one PDF page to export.".to_string());
    }

    let (image_format, extension, _) = converter::parse_pdf_target(&target_format)?;
    let target = pdf_state
        .context_targets
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .get(&token)
        .cloned()
        .ok_or_else(|| "The PDF context-menu session could not be found.".to_string())?;

    let cached_pdf = pdf_state
        .documents
        .lock()
        .map_err(|_| "The PDF store is unavailable.".to_string())?
        .get(&token)
        .cloned();

    let mut unique_pages = Vec::with_capacity(pages.len());
    let mut seen_pages = HashSet::with_capacity(pages.len());

    for page_number in pages {
        if page_number == 0 {
            return Err("PDF page numbers start at 1.".to_string());
        }

        if seen_pages.insert(page_number) {
            unique_pages.push(page_number);
        }
    }

    let app_handle = app.clone();

    let saved_paths =
        tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>, String> {
            let stored = match cached_pdf {
                Some(stored) => stored,
                None => {
                    let bytes = std::fs::read(&target.file_path)
                        .map_err(|error| format!("Could not read the PDF file: {error}"))?;
                    let file_name = target
                        .file_path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("document.pdf")
                        .to_string();
                    StoredPdf {
                        file_name,
                        bytes: Arc::from(bytes),
                    }
                }
            };

            let rendered = render_selected_pdf_pages(
                &app_handle,
                &stored.file_name,
                &stored.bytes,
                image_format,
                extension,
                &unique_pages,
            )?;

            let mut saved_paths = Vec::with_capacity(rendered.len());

            for (_, output_name, output_bytes) in rendered {
                let output_path = converter::unique_output_path(&target.output_dir, &output_name);
                std::fs::write(&output_path, &output_bytes).map_err(|error| {
                    format!("Could not save {}: {error}", output_path.display())
                })?;
                saved_paths.push(output_path.to_string_lossy().into_owned());
            }

            Ok(saved_paths)
        })
        .await
        .map_err(|error| error.to_string())??;

    if let Ok(mut documents) = pdf_state.documents.lock() {
        documents.remove(&token);
    }
    if let Ok(mut targets) = pdf_state.context_targets.lock() {
        targets.remove(&token);
    }

    Ok(saved_paths)
}

#[tauri::command]
fn discard_pdf(state: tauri::State<'_, PdfState>, token: String) {
    if let Ok(mut documents) = state.documents.lock() {
        documents.remove(&token);
    }
    if let Ok(mut targets) = state.context_targets.lock() {
        targets.remove(&token);
    }
}

#[tauri::command]
async fn save_converted_files(
    state: tauri::State<'_, ConversionState>,
    ids: Vec<String>,
) -> Result<Option<Vec<String>>, String> {
    let files: Vec<(String, Arc<[u8]>)> = {
        let store = state
            .files
            .lock()
            .map_err(|_| "The conversion store is unavailable.".to_string())?;

        ids.iter()
            .filter_map(|id| {
                store
                    .get(id)
                    .map(|file| (file.file_name.clone(), Arc::clone(&file.bytes)))
            })
            .collect()
    };

    if files.is_empty() {
        return Ok(Some(Vec::new()));
    }

    let saved_paths =
        tauri::async_runtime::spawn_blocking(move || -> Result<Option<Vec<String>>, String> {
            let Some(folder) = rfd::FileDialog::new()
                .set_title("Select output folder")
                .pick_folder()
            else {
                return Ok(None);
            };

            let mut saved_paths = Vec::with_capacity(files.len());

            for (file_name, bytes) in files {
                let path = converter::unique_output_path(&folder, &file_name);

                std::fs::write(&path, &*bytes)
                    .map_err(|error| format!("Could not save {}: {error}", path.display()))?;

                saved_paths.push(path.to_string_lossy().to_string());
            }

            Ok(Some(saved_paths))
        })
        .await
        .map_err(|error| error.to_string())??;

    Ok(saved_paths)
}

#[tauri::command]
fn discard_converted_file(state: tauri::State<'_, ConversionState>, id: String) {
    if let Ok(mut files) = state.files.lock() {
        files.remove(&id);
    }
}

fn build_tauri_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            enable_context_menu,
            disable_context_menu,
            convert_image,
            convert_audio,
            convert_document,
            prepare_pdf,
            get_pdf_page_previews,
            convert_pdf,
            convert_pdf_to_document,
            export_context_pdf_pages,
            discard_pdf,
            save_converted_files,
            discard_converted_file
        ])
}

fn run_context_pdf_picker(file_path: PathBuf, display_target: &'static str) {
    let token = next_pdf_token();
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("document.pdf")
        .to_string();
    let output_dir = file_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let pdf_state = PdfState::default();
    if let Ok(mut targets) = pdf_state.context_targets.lock() {
        targets.insert(
            token.clone(),
            ContextPdfTarget {
                file_path,
                output_dir,
            },
        );
    }

    let picker_url = format!(
        "index.html?window=pdf-page-picker&mode=context-menu&token={token}&fileName={}&target={}",
        encode_query_component(&file_name),
        encode_query_component(display_target),
    );
    let window_label = format!("pdf-page-picker-{token}");

    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();

    #[cfg(dev)]
    configure_dev_pdf_picker_url(&mut context);

    build_tauri_builder()
        .manage(ConversionState::default())
        .manage(pdf_state)
        .setup(move |app| {
            WebviewWindowBuilder::new(
                app,
                window_label,
                WebviewUrl::App(PathBuf::from(picker_url)),
            )
            .title("Select PDF pages")
            .inner_size(760.0, 620.0)
            .min_inner_size(520.0, 420.0)
            .center()
            .resizable(true)
            .decorations(true)
            .build()?;

            Ok(())
        })
        .run(context)
        .expect("error while running PDF page picker");
}

#[cfg(dev)]
fn configure_dev_pdf_picker_url(context: &mut tauri::Context<tauri::Wry>) {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream, ToSocketAddrs};
    use std::time::Duration;

    if let Some(dev_url) = context.config().build.dev_url.as_ref() {
        if let (Some(host), Some(port)) = (dev_url.host_str(), dev_url.port_or_known_default()) {
            if let Ok(addrs) = (host, port).to_socket_addrs() {
                for addr in addrs {
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
                        return;
                    }
                }
            }
        }
    }

    let dist_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    if !dist_dir.join("index.html").is_file() {
        return;
    }

    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(local_addr) = listener.local_addr() else {
        return;
    };
    let Ok(fallback_url) = tauri::Url::parse(&format!("http://{local_addr}")) else {
        return;
    };

    context.config_mut().build.dev_url = Some(fallback_url);

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let dist_root = dist_dir.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(&stream);
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    return;
                }

                let raw_target = request_line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/");
                let rel_path = raw_target
                    .split(&['?', '#'])
                    .next()
                    .unwrap_or("/")
                    .trim_start_matches('/');

                let mut target_path = dist_root.clone();
                if rel_path.is_empty() {
                    target_path.push("index.html");
                } else {
                    for component in Path::new(rel_path).components() {
                        if let std::path::Component::Normal(part) = component {
                            target_path.push(part);
                        }
                    }
                }

                if !target_path.is_file() {
                    target_path = dist_root.join("index.html");
                }

                let Ok(body) = std::fs::read(&target_path) else {
                    return;
                };

                let content_type = match target_path.extension().and_then(|e| e.to_str()) {
                    Some("html") => "text/html; charset=utf-8",
                    Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
                    Some("css") => "text/css; charset=utf-8",
                    Some("woff2") => "font/woff2",
                    Some("svg") => "image/svg+xml",
                    Some("png") => "image/png",
                    Some("ico") => "image/x-icon",
                    Some("json") => "application/json",
                    _ => "application/octet-stream",
                };

                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );

                let mut writer = stream;
                let _ = writer.write_all(header.as_bytes());
                let _ = writer.write_all(&body);
            });
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() == 4 && args[1] == "--convert" {
        let target_ext = &args[2];
        let file_path = &args[3];
        let path = Path::new(file_path);

        if converter::is_pdf_path(path) {
            if !path.is_file() {
                eprintln!("Source PDF does not exist: {file_path}");
                return;
            }

            if let Ok(doc_target) = converter::parse_pdf_document_target(target_ext) {
                if let Err(err) = convert_pdf_to_document_headless(path, doc_target) {
                    eprintln!("Conversion error: {err}");
                }
                return;
            }

            match converter::parse_pdf_target(target_ext) {
                Ok((_, _, display_target)) => {
                    run_context_pdf_picker(path.to_path_buf(), display_target);
                }
                Err(err) => eprintln!("Conversion error: {err}"),
            }
            return;
        }

        if let Err(err) = converter::convert_file(file_path, target_ext) {
            eprintln!("Conversion error: {err}");
        }
        return;
    }

    build_tauri_builder()
        .manage(ConversionState::default())
        .manage(PdfState::default())
        .setup(|_app| {
            std::thread::spawn(|| {
                if let Err(err) = registry::register_context_menus_if_needed() {
                    eprintln!("Failed to register context menus: {err}");
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use crate::converter::{
        DecodedAudio, convert_file, decode_audio, encode_aac, encode_aiff, encode_flac,
        encode_m4a, encode_mp3, encode_wav, is_pdf_path, parse_pdf_target, pdf_page_output_name,
    };
    use image::{DynamicImage, RgbaImage};
    use pdfium_render::prelude::{PdfRenderConfig, Pdfium};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn audio_round_trips_through_all_encoders() {
        let sample_rate = 44_100;
        let channels = 2;
        let frame_count = 4_410;
        let mut samples = Vec::with_capacity(frame_count * channels);

        for frame in 0..frame_count {
            let value = ((frame as f32 / sample_rate as f32) * 440.0 * std::f32::consts::TAU).sin()
                * 0.25;

            samples.push(value);
            samples.push(value);
        }

        let audio = DecodedAudio {
            samples,
            sample_rate,
            channels,
        };

        let wav = encode_wav(&audio).expect("encode wav");
        let decoded_wav = decode_audio("test.wav", wav).expect("decode wav");

        assert_eq!(decoded_wav.sample_rate, sample_rate);
        assert_eq!(decoded_wav.channels, channels);
        assert_eq!(decoded_wav.samples.len(), frame_count * channels);

        let flac = encode_flac(&decoded_wav).expect("encode flac");
        let decoded_flac = decode_audio("test.flac", flac).expect("decode flac");

        assert_eq!(decoded_flac.sample_rate, sample_rate);
        assert_eq!(decoded_flac.channels, channels);
        assert_eq!(decoded_flac.samples.len(), frame_count * channels);

        let mp3 = encode_mp3(&audio).expect("encode mp3");
        let decoded_mp3 = decode_audio("test.mp3", mp3).expect("decode mp3");

        assert_eq!(decoded_mp3.sample_rate, sample_rate);
        assert_eq!(decoded_mp3.channels, channels);
        assert!(!decoded_mp3.samples.is_empty());

        let aac = encode_aac(&audio).expect("encode aac");
        let decoded_aac = decode_audio("test.aac", aac).expect("decode aac");

        assert_eq!(decoded_aac.sample_rate, sample_rate);
        assert_eq!(decoded_aac.channels, channels);
        assert!(!decoded_aac.samples.is_empty());

        let m4a = encode_m4a(&audio).expect("encode m4a");
        let decoded_m4a = decode_audio("test.m4a", m4a).expect("decode m4a");

        assert_eq!(decoded_m4a.sample_rate, sample_rate);
        assert_eq!(decoded_m4a.channels, channels);
        assert!(!decoded_m4a.samples.is_empty());

        let aiff = encode_aiff(&audio).expect("encode aiff");
        let decoded_aiff = decode_audio("test.aiff", aiff).expect("decode aiff");

        assert_eq!(decoded_aiff.sample_rate, sample_rate);
        assert_eq!(decoded_aiff.channels, channels);
        assert_eq!(decoded_aiff.samples.len(), frame_count * channels);
    }

    #[test]
    fn document_conversions_round_trip() {
        let model = rwml::DocBuilder::new()
            .heading(1, "WinCipher")
            .paragraph("Document conversion works.")
            .build();
        let docx = rwml::write_docx(&model);

        let document = rwml::Document::open(&docx).expect("open generated docx");
        let markdown = document.to_markdown();
        let html = document.to_html();

        assert!(markdown.contains("WinCipher"));
        assert!(html.contains("WinCipher"));

        let rewritten = document.to_docx();
        rwml::Document::open(&rewritten).expect("open rewritten docx");

        let pdf = docxide_pdf::convert_docx_bytes_to_pdf_bytes(&docx)
            .or_else(|_| dxpdf::convert(&docx))
            .expect("convert docx to pdf");

        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn pdf_pages_render_to_images() {
        assert_eq!(
            pdf_page_output_name("report.pdf", 2, "png"),
            "report_page_2.png"
        );

        let pdfium_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/pdfium.dll");
        let pdfium = Pdfium::new(
            Pdfium::bind_to_library(&pdfium_path).expect("bind to bundled PDFium library"),
        );

        let model = rwml::DocBuilder::new()
            .heading(1, "WinCipher")
            .paragraph("PDF rendering works.")
            .build();
        let docx = rwml::write_docx(&model);
        let pdf = docxide_pdf::convert_docx_bytes_to_pdf_bytes(&docx)
            .or_else(|_| dxpdf::convert(&docx))
            .expect("convert docx to pdf");

        let document = pdfium
            .load_pdf_from_byte_slice(&pdf, None)
            .expect("load generated pdf");
        assert!(document.pages().len() > 0);

        let config = PdfRenderConfig::new()
            .set_target_width(2000)
            .set_maximum_height(2000);
        let page = document.pages().get(0).expect("get first pdf page");
        let image = page
            .render_with_config(&config)
            .expect("render pdf page")
            .as_image();

        assert!(image.width() > 0);
        assert!(image.width() <= 2000);
        assert!(image.height() <= 2000);
    }

    #[test]
    fn headless_convert_file_handles_images_and_pdf_routing() {
        assert!(is_pdf_path(Path::new("sample.PDF")));
        assert!(!is_pdf_path(Path::new("sample.png")));
        assert_eq!(parse_pdf_target("jpg").expect("jpg").2, "JPG/JPEG");
        assert_eq!(parse_pdf_target("png").expect("png").2, "PNG");
        assert_eq!(parse_pdf_target("webp").expect("webp").2, "WEBP");
        assert!(parse_pdf_target("mp3").is_err());

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("wincipher_ctx_test_{unique}"));
        std::fs::create_dir_all(&temp_dir).expect("create temp dir");

        let src_png = temp_dir.join("photo.png");
        let image = DynamicImage::ImageRgba8(RgbaImage::new(4, 4));
        image.save(&src_png).expect("save source png");

        let first_jpg = convert_file(src_png.to_str().expect("utf8 path"), "jpg")
            .expect("convert png to jpg");
        assert!(first_jpg.ends_with("photo.jpg"));
        assert!(Path::new(&first_jpg).is_file());

        let second_jpg = convert_file(src_png.to_str().expect("utf8 path"), "jpg")
            .expect("convert png to jpg without overwrite");
        assert!(second_jpg.ends_with("photo (1).jpg"));
        assert!(Path::new(&second_jpg).is_file());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn expanded_image_and_document_formats_convert() {
        use crate::converter::{
            DocumentTargetFormat, convert_document_bytes, convert_image_bytes,
            format_pdf_pages_as_document, parse_image_target,
        };

        let big_image = DynamicImage::ImageRgba8(RgbaImage::new(300, 150));
        let mut png_bytes = Vec::new();
        big_image
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .expect("encode test png");

        for target_name in [
            "jpg", "webp", "bmp", "gif", "tiff", "ico", "tga", "pnm", "qoi", "hdr", "ff", "pdf",
        ] {
            let target = parse_image_target(target_name).expect(target_name);
            let output = convert_image_bytes("big.png", &png_bytes, target)
                .unwrap_or_else(|error| panic!("failed to convert PNG -> {target_name}: {error}"));
            assert!(!output.is_empty(), "empty output for {target_name}");
            if target_name == "pdf" {
                assert!(output.starts_with(b"%PDF"));
            }
        }

        let md = b"# Title\n\nHello **world** and [link](https://example.com)\n\n- one\n- two\n";
        let html = convert_document_bytes("notes.md", md, DocumentTargetFormat::Html)
            .expect("md to html");
        assert!(String::from_utf8_lossy(&html).contains("<h1>Title</h1>"));
        let txt = convert_document_bytes("notes.md", md, DocumentTargetFormat::Txt)
            .expect("md to txt");
        assert!(String::from_utf8_lossy(&txt).contains("Hello world"));
        let docx = convert_document_bytes("notes.md", md, DocumentTargetFormat::Docx)
            .expect("md to docx");
        rwml::Document::open(&docx).expect("open md-generated docx");

        let from_html = convert_document_bytes("page.html", &html, DocumentTargetFormat::Markdown)
            .expect("html to md");
        assert!(String::from_utf8_lossy(&from_html).contains("# Title"));

        let pdf_pages = vec![(1, "First page text".to_string()), (2, "Second page text".to_string())];
        let pdf_txt = format_pdf_pages_as_document("doc.pdf", &pdf_pages, DocumentTargetFormat::Txt)
            .expect("pdf pages to txt");
        assert!(String::from_utf8_lossy(&pdf_txt).contains("First page text"));
        let pdf_md = format_pdf_pages_as_document("doc.pdf", &pdf_pages, DocumentTargetFormat::Markdown)
            .expect("pdf pages to md");
        assert!(String::from_utf8_lossy(&pdf_md).contains("## Page 2"));
        let pdf_docx = format_pdf_pages_as_document("doc.pdf", &pdf_pages, DocumentTargetFormat::Docx)
            .expect("pdf pages to docx");
        rwml::Document::open(&pdf_docx).expect("open pdf-generated docx");
    }
}
