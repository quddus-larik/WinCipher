use flacenc::component::BitRepr;
use flacenc::error::Verify;
use image::{DynamicImage, GenericImageView, ImageFormat};
use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use pdf_writer::{Content, Filter, Name, Pdf, Rect, Ref};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub(crate) struct DecodedAudio {
    pub(crate) samples: Vec<f32>,
    pub(crate) sample_rate: u32,
    pub(crate) channels: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum ImageTargetFormat {
    Raster(ImageFormat, &'static str),
    Pdf,
}

impl ImageTargetFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Raster(_, extension) => extension,
            Self::Pdf => "pdf",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum AudioTargetFormat {
    Wav,
    Flac,
    Mp3,
    Aac,
    M4a,
    Aiff,
}

impl AudioTargetFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Aac => "aac",
            Self::M4a => "m4a",
            Self::Aiff => "aiff",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentTargetFormat {
    Docx,
    Markdown,
    Html,
    Txt,
    Pdf,
}

impl DocumentTargetFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Txt => "txt",
            Self::Pdf => "pdf",
        }
    }
}

enum SourceKind {
    Image,
    Audio,
    Document,
    Pdf,
}

pub(crate) fn is_pdf_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

pub(crate) fn is_supported_document_extension(extension: &str) -> bool {
    extension.eq_ignore_ascii_case("doc")
        || extension.eq_ignore_ascii_case("docx")
        || extension.eq_ignore_ascii_case("txt")
        || extension.eq_ignore_ascii_case("md")
        || extension.eq_ignore_ascii_case("markdown")
        || extension.eq_ignore_ascii_case("html")
        || extension.eq_ignore_ascii_case("htm")
}

fn classify_extension(extension: &str) -> Option<SourceKind> {
    if extension.eq_ignore_ascii_case("png")
        || extension.eq_ignore_ascii_case("jpg")
        || extension.eq_ignore_ascii_case("jpeg")
        || extension.eq_ignore_ascii_case("jfif")
        || extension.eq_ignore_ascii_case("webp")
        || extension.eq_ignore_ascii_case("gif")
        || extension.eq_ignore_ascii_case("bmp")
        || extension.eq_ignore_ascii_case("tif")
        || extension.eq_ignore_ascii_case("tiff")
        || extension.eq_ignore_ascii_case("ico")
        || extension.eq_ignore_ascii_case("tga")
        || extension.eq_ignore_ascii_case("pnm")
        || extension.eq_ignore_ascii_case("ppm")
        || extension.eq_ignore_ascii_case("pgm")
        || extension.eq_ignore_ascii_case("pbm")
        || extension.eq_ignore_ascii_case("pam")
        || extension.eq_ignore_ascii_case("qoi")
        || extension.eq_ignore_ascii_case("hdr")
        || extension.eq_ignore_ascii_case("ff")
        || extension.eq_ignore_ascii_case("heic")
        || extension.eq_ignore_ascii_case("heif")
    {
        Some(SourceKind::Image)
    } else if extension.eq_ignore_ascii_case("mp1")
        || extension.eq_ignore_ascii_case("mp2")
        || extension.eq_ignore_ascii_case("mp3")
        || extension.eq_ignore_ascii_case("wav")
        || extension.eq_ignore_ascii_case("wave")
        || extension.eq_ignore_ascii_case("flac")
        || extension.eq_ignore_ascii_case("aac")
        || extension.eq_ignore_ascii_case("m4a")
        || extension.eq_ignore_ascii_case("m4b")
        || extension.eq_ignore_ascii_case("mp4a")
        || extension.eq_ignore_ascii_case("ogg")
        || extension.eq_ignore_ascii_case("oga")
        || extension.eq_ignore_ascii_case("aiff")
        || extension.eq_ignore_ascii_case("aif")
        || extension.eq_ignore_ascii_case("aifc")
        || extension.eq_ignore_ascii_case("caf")
        || extension.eq_ignore_ascii_case("mka")
        || extension.eq_ignore_ascii_case("mp4")
        || extension.eq_ignore_ascii_case("m4v")
        || extension.eq_ignore_ascii_case("mov")
        || extension.eq_ignore_ascii_case("mkv")
    {
        Some(SourceKind::Audio)
    } else if is_supported_document_extension(extension) {
        Some(SourceKind::Document)
    } else if extension.eq_ignore_ascii_case("pdf") {
        Some(SourceKind::Pdf)
    } else {
        None
    }
}

pub(crate) fn parse_target_format(format: &str) -> Result<(ImageFormat, &'static str), String> {
    let trimmed = format.trim();

    if trimmed.eq_ignore_ascii_case("PNG") {
        Ok((ImageFormat::Png, "png"))
    } else if trimmed.eq_ignore_ascii_case("JPG")
        || trimmed.eq_ignore_ascii_case("JPEG")
        || trimmed.eq_ignore_ascii_case("JPG/JPEG")
    {
        Ok((ImageFormat::Jpeg, "jpg"))
    } else if trimmed.eq_ignore_ascii_case("WEBP") {
        Ok((ImageFormat::WebP, "webp"))
    } else if trimmed.eq_ignore_ascii_case("BMP") {
        Ok((ImageFormat::Bmp, "bmp"))
    } else if trimmed.eq_ignore_ascii_case("GIF") {
        Ok((ImageFormat::Gif, "gif"))
    } else if trimmed.eq_ignore_ascii_case("TIFF") || trimmed.eq_ignore_ascii_case("TIF") {
        Ok((ImageFormat::Tiff, "tiff"))
    } else if trimmed.eq_ignore_ascii_case("ICO") {
        Ok((ImageFormat::Ico, "ico"))
    } else if trimmed.eq_ignore_ascii_case("TGA") {
        Ok((ImageFormat::Tga, "tga"))
    } else if trimmed.eq_ignore_ascii_case("PNM")
        || trimmed.eq_ignore_ascii_case("PPM")
        || trimmed.eq_ignore_ascii_case("PGM")
        || trimmed.eq_ignore_ascii_case("PBM")
        || trimmed.eq_ignore_ascii_case("PAM")
    {
        Ok((ImageFormat::Pnm, "ppm"))
    } else if trimmed.eq_ignore_ascii_case("QOI") {
        Ok((ImageFormat::Qoi, "qoi"))
    } else if trimmed.eq_ignore_ascii_case("HDR") {
        Ok((ImageFormat::Hdr, "hdr"))
    } else if trimmed.eq_ignore_ascii_case("FF") || trimmed.eq_ignore_ascii_case("FARBFELD") {
        Ok((ImageFormat::Farbfeld, "ff"))
    } else {
        Err(format!("Unsupported target format: {format}"))
    }
}

pub(crate) fn parse_image_target(format: &str) -> Result<ImageTargetFormat, String> {
    if format.trim().eq_ignore_ascii_case("PDF") {
        return Ok(ImageTargetFormat::Pdf);
    }

    let (image_format, extension) = parse_target_format(format)?;
    Ok(ImageTargetFormat::Raster(image_format, extension))
}

pub(crate) fn parse_pdf_target(
    format: &str,
) -> Result<(ImageFormat, &'static str, &'static str), String> {
    let trimmed = format.trim();

    if trimmed.eq_ignore_ascii_case("PNG") {
        Ok((ImageFormat::Png, "png", "PNG"))
    } else if trimmed.eq_ignore_ascii_case("JPG")
        || trimmed.eq_ignore_ascii_case("JPEG")
        || trimmed.eq_ignore_ascii_case("JPG/JPEG")
    {
        Ok((ImageFormat::Jpeg, "jpg", "JPG/JPEG"))
    } else if trimmed.eq_ignore_ascii_case("WEBP") {
        Ok((ImageFormat::WebP, "webp", "WEBP"))
    } else if trimmed.eq_ignore_ascii_case("BMP") {
        Ok((ImageFormat::Bmp, "bmp", "BMP"))
    } else if trimmed.eq_ignore_ascii_case("GIF") {
        Ok((ImageFormat::Gif, "gif", "GIF"))
    } else if trimmed.eq_ignore_ascii_case("TIFF") || trimmed.eq_ignore_ascii_case("TIF") {
        Ok((ImageFormat::Tiff, "tiff", "TIFF"))
    } else if trimmed.eq_ignore_ascii_case("TGA") {
        Ok((ImageFormat::Tga, "tga", "TGA"))
    } else if trimmed.eq_ignore_ascii_case("QOI") {
        Ok((ImageFormat::Qoi, "qoi", "QOI"))
    } else if trimmed.eq_ignore_ascii_case("ICO") {
        Ok((ImageFormat::Ico, "ico", "ICO"))
    } else if trimmed.eq_ignore_ascii_case("PNM") || trimmed.eq_ignore_ascii_case("PPM") {
        Ok((ImageFormat::Pnm, "ppm", "PNM"))
    } else {
        Err(format!("Unsupported PDF output format: {format}"))
    }
}

pub(crate) fn parse_pdf_document_target(format: &str) -> Result<DocumentTargetFormat, String> {
    let target = parse_document_target(format)?;

    match target {
        DocumentTargetFormat::Txt
        | DocumentTargetFormat::Markdown
        | DocumentTargetFormat::Html
        | DocumentTargetFormat::Docx => Ok(target),
        DocumentTargetFormat::Pdf => Err("PDF cannot be converted to PDF.".to_string()),
    }
}

pub(crate) fn parse_audio_target(format: &str) -> Result<AudioTargetFormat, String> {
    let trimmed = format.trim();

    if trimmed.eq_ignore_ascii_case("WAV") {
        Ok(AudioTargetFormat::Wav)
    } else if trimmed.eq_ignore_ascii_case("FLAC") {
        Ok(AudioTargetFormat::Flac)
    } else if trimmed.eq_ignore_ascii_case("MP3") {
        Ok(AudioTargetFormat::Mp3)
    } else if trimmed.eq_ignore_ascii_case("AAC") {
        Ok(AudioTargetFormat::Aac)
    } else if trimmed.eq_ignore_ascii_case("M4A") || trimmed.eq_ignore_ascii_case("MP4A") {
        Ok(AudioTargetFormat::M4a)
    } else if trimmed.eq_ignore_ascii_case("AIFF") || trimmed.eq_ignore_ascii_case("AIF") {
        Ok(AudioTargetFormat::Aiff)
    } else {
        Err(format!("Unsupported audio output format: {format}"))
    }
}

pub(crate) fn parse_document_target(format: &str) -> Result<DocumentTargetFormat, String> {
    let trimmed = format.trim();

    if trimmed.eq_ignore_ascii_case("DOCX") {
        Ok(DocumentTargetFormat::Docx)
    } else if trimmed.eq_ignore_ascii_case("MARKDOWN") || trimmed.eq_ignore_ascii_case("MD") {
        Ok(DocumentTargetFormat::Markdown)
    } else if trimmed.eq_ignore_ascii_case("HTML") || trimmed.eq_ignore_ascii_case("HTM") {
        Ok(DocumentTargetFormat::Html)
    } else if trimmed.eq_ignore_ascii_case("TXT") || trimmed.eq_ignore_ascii_case("TEXT") {
        Ok(DocumentTargetFormat::Txt)
    } else if trimmed.eq_ignore_ascii_case("PDF") {
        Ok(DocumentTargetFormat::Pdf)
    } else {
        Err(format!("Unsupported document output format: {format}"))
    }
}

pub(crate) fn output_file_name(file_name: &str, extension: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("converted");

    format!("{stem}.{extension}")
}

pub(crate) fn unique_output_path(folder: &Path, file_name: &str) -> PathBuf {
    let candidate = folder.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("converted");
    let extension = path.extension().and_then(|extension| extension.to_str());

    for index in 1u32.. {
        let name = match extension {
            Some(extension) => format!("{stem} ({index}).{extension}"),
            None => format!("{stem} ({index})"),
        };
        let candidate = folder.join(name);

        if !candidate.exists() {
            return candidate;
        }
    }

    unreachable!()
}

pub(crate) fn pdf_page_output_name(file_name: &str, page_number: usize, extension: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("converted");

    format!("{stem}_page_{page_number}.{extension}")
}

pub(crate) fn encode_image(image: DynamicImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let mut output = Cursor::new(Vec::new());

    match format {
        ImageFormat::Jpeg => image
            .into_rgb8()
            .write_to(&mut output, format)
            .map_err(|error| format!("Could not encode the image: {error}"))?,
        ImageFormat::Hdr => image
            .into_rgb32f()
            .write_to(&mut output, format)
            .map_err(|error| format!("Could not encode the image: {error}"))?,
        ImageFormat::Farbfeld => image
            .into_rgba16()
            .write_to(&mut output, format)
            .map_err(|error| format!("Could not encode the image: {error}"))?,
        ImageFormat::Ico => {
            let resized = if image.width() > 256 || image.height() > 256 {
                image.thumbnail(256, 256)
            } else {
                image
            };
            resized
                .into_rgba8()
                .write_to(&mut output, format)
                .map_err(|error| format!("Could not encode the image: {error}"))?;
        }
        ImageFormat::Gif | ImageFormat::WebP | ImageFormat::Qoi | ImageFormat::Tga => {
            if image.color().has_alpha() {
                image
                    .into_rgba8()
                    .write_to(&mut output, format)
                    .map_err(|error| format!("Could not encode the image: {error}"))?;
            } else {
                image
                    .into_rgb8()
                    .write_to(&mut output, format)
                    .map_err(|error| format!("Could not encode the image: {error}"))?;
            }
        }
        ImageFormat::Bmp | ImageFormat::Pnm => image
            .into_rgb8()
            .write_to(&mut output, format)
            .map_err(|error| format!("Could not encode the image: {error}"))?,
        _ => image
            .write_to(&mut output, format)
            .map_err(|error| format!("Could not encode the image: {error}"))?,
    }

    Ok(output.into_inner())
}

pub(crate) fn encode_image_to_pdf(image: DynamicImage) -> Result<Vec<u8>, String> {
    use pdf_writer::Finish as _;

    let width = image.width();
    let height = image.height();

    if width == 0 || height == 0 {
        return Err("Cannot convert an empty image to PDF.".to_string());
    }

    let level = CompressionLevel::DefaultLevel as u8;
    let has_alpha = image.color().has_alpha();
    let mask = has_alpha.then(|| {
        let alphas: Vec<u8> = image.pixels().map(|(_, _, pixel)| pixel.0[3]).collect();
        compress_to_vec_zlib(&alphas, level)
    });
    let rgb = image.into_rgb8();
    let encoded = compress_to_vec_zlib(rgb.as_raw(), level);

    // PDF page dimensions are capped at 14,400 pt per side.
    const MAX_PDF_DIM: f32 = 14_400.0;
    let max_side = width.max(height) as f32;
    let scale = if max_side > MAX_PDF_DIM {
        MAX_PDF_DIM / max_side
    } else {
        1.0
    };
    let page_width = width as f32 * scale;
    let page_height = height as f32 * scale;

    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let page_id = Ref::new(3);
    let image_id = Ref::new(4);
    let content_id = Ref::new(5);
    let s_mask_id = Ref::new(6);
    let image_name = Name(b"Im1");

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids([page_id]).count(1);

    let mut page = pdf.page(page_id);
    page.media_box(Rect::new(0.0, 0.0, page_width, page_height));
    page.parent(page_tree_id);
    page.contents(content_id);
    page.resources().x_objects().pair(image_name, image_id);
    page.finish();

    let mut image_obj = pdf.image_xobject(image_id, &encoded);
    image_obj.filter(Filter::FlateDecode);
    image_obj.width(width as i32);
    image_obj.height(height as i32);
    image_obj.color_space().device_rgb();
    image_obj.bits_per_component(8);
    if mask.is_some() {
        image_obj.s_mask(s_mask_id);
    }
    image_obj.finish();

    if let Some(alpha_bytes) = &mask {
        let mut s_mask = pdf.image_xobject(s_mask_id, alpha_bytes);
        s_mask.filter(Filter::FlateDecode);
        s_mask.width(width as i32);
        s_mask.height(height as i32);
        s_mask.color_space().device_gray();
        s_mask.bits_per_component(8);
        s_mask.finish();
    }

    let mut content = Content::new();
    content.save_state();
    content.transform([page_width, 0.0, 0.0, page_height, 0.0, 0.0]);
    content.x_object(image_name);
    content.restore_state();
    pdf.stream(content_id, &content.finish());

    Ok(pdf.finish())
}

pub(crate) fn convert_image_bytes(
    file_name: &str,
    input: &[u8],
    target: ImageTargetFormat,
) -> Result<Vec<u8>, String> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if extension.eq_ignore_ascii_case("heic") || extension.eq_ignore_ascii_case("heif") {
        return Err(
            "HEIC/HEIF images are not supported by the image converter yet. Convert them to JPG or PNG first."
                .to_string(),
        );
    }

    let image = image::load_from_memory(input)
        .map_err(|error| format!("Could not decode image: {error}"))?;

    match target {
        ImageTargetFormat::Raster(format, _) => encode_image(image, format),
        ImageTargetFormat::Pdf => encode_image_to_pdf(image),
    }
}

pub(crate) fn decode_audio(file_name: &str, data: Vec<u8>) -> Result<DecodedAudio, String> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(data)), Default::default());
    let mut hint = Hint::new();

    if let Some(extension) = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        hint.with_extension(extension);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| format!("Could not read the audio file: {error}"))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| "No audio track was found in this file.".to_string())?;
    let track_id = track.id;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| "The audio track uses an unsupported codec.".to_string())?;

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| format!("Unsupported audio codec: {error}"))?;

    const MAX_INITIAL_SAMPLE_RESERVE: usize = 16_777_216;
    let initial_capacity = track
        .num_frames
        .zip(
            codec_params
                .channels
                .as_ref()
                .map(|channels| channels.count() as u64),
        )
        .and_then(|(frames, channels)| usize::try_from(frames.saturating_mul(channels)).ok())
        .map(|count| count.min(MAX_INITIAL_SAMPLE_RESERVE))
        .unwrap_or(0);
    let mut samples: Vec<f32> = Vec::with_capacity(initial_capacity);
    let mut sample_rate = 0;
    let mut channels = 0;

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            // Chained streams are outside the scope of the converter. Treat the end of the
            // first stream as the end of the file.
            Ok(None) | Err(SymphoniaError::ResetRequired) => break,
            Err(error) => return Err(format!("Could not read the audio file: {error}")),
        };

        if packet.track_id != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(audio) => {
                if sample_rate == 0 {
                    sample_rate = audio.spec().rate();
                    channels = audio.spec().channels().count();
                }

                let start = samples.len();
                samples.resize(start + audio.samples_interleaved(), 0.0);
                audio.copy_to_slice_interleaved(&mut samples[start..]);
            }
            Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
            Err(error) => return Err(format!("Could not decode the audio file: {error}")),
        }
    }

    if sample_rate == 0 || channels == 0 || samples.is_empty() {
        return Err("The audio file did not contain any decodable samples.".to_string());
    }

    // Only keep complete frames so the encoders always receive channel-interleaved frames.
    let frame_count = samples.len() / channels;
    samples.truncate(frame_count * channels);

    Ok(DecodedAudio {
        samples,
        sample_rate,
        channels,
    })
}

fn sample_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

pub(crate) fn encode_wav(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec {
        channels: u16::try_from(audio.channels)
            .map_err(|_| "WAV output supports at most 65535 channels.".to_string())?,
        sample_rate: audio.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut cursor = Cursor::new(Vec::with_capacity(44 + audio.samples.len().saturating_mul(2)));

    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)
            .map_err(|error| format!("Could not create the WAV file: {error}"))?;

        for &sample in &audio.samples {
            writer
                .write_sample(sample_to_i16(sample))
                .map_err(|error| format!("Could not encode the WAV file: {error}"))?;
        }

        writer
            .finalize()
            .map_err(|error| format!("Could not finish the WAV file: {error}"))?;
    }

    Ok(cursor.into_inner())
}

fn flac_block_size(frame_count: usize) -> usize {
    const MIN_BLOCK_SIZE: usize = 32;
    const MAX_BLOCK_SIZE: usize = 4096;

    if frame_count < MIN_BLOCK_SIZE {
        return MIN_BLOCK_SIZE;
    }

    // Symphonia's FLAC probe rejects streams whose final block is shorter than the
    // configured block size. Prefer a block size that divides the stream exactly.
    for size in (MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE).rev() {
        if frame_count % size == 0 {
            return size;
        }
    }

    MAX_BLOCK_SIZE
}

pub(crate) fn encode_flac(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    if audio.channels == 0 || audio.channels > 8 {
        return Err("FLAC output supports between 1 and 8 channels.".to_string());
    }

    let frame_count = audio.samples.len() / audio.channels;
    let block_size = flac_block_size(frame_count);
    let padded_frame_count = frame_count.div_ceil(block_size) * block_size;

    let mut config = flacenc::config::Encoder::default();
    config.block_size = block_size;
    let config = config
        .into_verified()
        .map_err(|error| format!("Could not configure the FLAC encoder: {error:?}"))?;

    let mut samples: Vec<i32> = audio
        .samples
        .iter()
        .map(|&sample| sample_to_i16(sample) as i32)
        .collect();
    samples.resize(padded_frame_count * audio.channels, 0);

    let source = flacenc::source::MemSource::from_samples(
        &samples,
        audio.channels,
        16,
        audio.sample_rate as usize,
    );

    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| format!("Could not encode the FLAC file: {error:?}"))?;

    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| format!("Could not write the FLAC file: {error:?}"))?;

    Ok(sink.as_slice().to_vec())
}

fn aac_bitrate(channels: usize) -> u32 {
    (channels as u32)
        .saturating_mul(64_000)
        .clamp(64_000, 512_000)
}

pub(crate) fn encode_mp3(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    if !matches!(audio.channels, 1 | 2) {
        return Err(format!(
            "MP3 output supports mono or stereo audio, not {} channels.",
            audio.channels
        ));
    }

    if !matches!(
        audio.sample_rate,
        8_000 | 11_025 | 12_000 | 16_000 | 22_050 | 24_000 | 32_000 | 44_100 | 48_000
    ) {
        return Err(format!(
            "MP3 output does not support a {} Hz sample rate.",
            audio.sample_rate
        ));
    }

    let channels = u16::try_from(audio.channels)
        .map_err(|_| "MP3 output supports at most 65535 channels.".to_string())?;
    let samples: Vec<i16> = audio
        .samples
        .iter()
        .map(|&sample| sample_to_i16(sample))
        .collect();
    let bitrate_kbps = if audio.channels == 1 { 128 } else { 192 };
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
        bitrate_kbps,
        vbr_quality: None,
    });

    encoder
        .push_pcm_s16(&samples, channels, audio.sample_rate)
        .map_err(|error| format!("Could not encode the MP3 file: {error:?}"))?;
    encoder.finish();

    let estimated_bytes = (samples.len() / audio.channels)
        .saturating_mul(bitrate_kbps as usize)
        / (8 * (audio.sample_rate as usize / 1000).max(1));
    let mut output = Vec::with_capacity(estimated_bytes.max(1024));

    loop {
        match encoder.next_packet() {
            Ok(packet) => output.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Eof) | Err(rusty_mp3::Error::Again) => break,
            Err(error) => return Err(format!("Could not encode the MP3 file: {error:?}")),
        }
    }

    Ok(output)
}

pub(crate) fn encode_aac(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    const AAC_SAMPLE_RATES: [u32; 12] = [
        96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025,
        8_000,
    ];

    if !AAC_SAMPLE_RATES.contains(&audio.sample_rate) {
        return Err(format!(
            "AAC output does not support a {} Hz sample rate.",
            audio.sample_rate
        ));
    }

    if !matches!(audio.channels, 1..=6 | 8) {
        return Err(format!(
            "AAC output does not support {} channels.",
            audio.channels
        ));
    }

    let channels = u8::try_from(audio.channels)
        .map_err(|_| "AAC output supports at most 255 channels.".to_string())?;
    let samples: Vec<i16> = audio
        .samples
        .iter()
        .map(|&sample| sample_to_i16(sample))
        .collect();
    let mut encoder = oxideav_aac::encoder::StreamEncoder::new(
        oxideav_aac::encoder::EncoderConfig {
            sample_rate: audio.sample_rate,
            channels,
            bitrate: aac_bitrate(audio.channels),
        },
    )
    .map_err(|error| format!("Could not configure the AAC encoder: {error:?}"))?;

    encoder
        .encode_all(&samples)
        .map_err(|error| format!("Could not encode the AAC file: {error:?}"))
}

fn mp4_sample_freq_index(sample_rate: u32) -> Result<mp4::SampleFreqIndex, String> {
    match sample_rate {
        96_000 => Ok(mp4::SampleFreqIndex::Freq96000),
        88_200 => Ok(mp4::SampleFreqIndex::Freq88200),
        64_000 => Ok(mp4::SampleFreqIndex::Freq64000),
        48_000 => Ok(mp4::SampleFreqIndex::Freq48000),
        44_100 => Ok(mp4::SampleFreqIndex::Freq44100),
        32_000 => Ok(mp4::SampleFreqIndex::Freq32000),
        24_000 => Ok(mp4::SampleFreqIndex::Freq24000),
        22_050 => Ok(mp4::SampleFreqIndex::Freq22050),
        16_000 => Ok(mp4::SampleFreqIndex::Freq16000),
        12_000 => Ok(mp4::SampleFreqIndex::Freq12000),
        11_025 => Ok(mp4::SampleFreqIndex::Freq11025),
        8_000 => Ok(mp4::SampleFreqIndex::Freq8000),
        7_350 => Ok(mp4::SampleFreqIndex::Freq7350),
        _ => Err(format!(
            "M4A output does not support a {sample_rate} Hz sample rate."
        )),
    }
}

fn mp4_channel_config(channels: usize) -> Result<mp4::ChannelConfig, String> {
    match channels {
        1 => Ok(mp4::ChannelConfig::Mono),
        2 => Ok(mp4::ChannelConfig::Stereo),
        3 => Ok(mp4::ChannelConfig::Three),
        4 => Ok(mp4::ChannelConfig::Four),
        5 => Ok(mp4::ChannelConfig::Five),
        6 => Ok(mp4::ChannelConfig::FiveOne),
        8 => Ok(mp4::ChannelConfig::SevenOne),
        _ => Err(format!("M4A output does not support {channels} channels.")),
    }
}

fn find_m4a_esds(output: &[u8]) -> Option<(usize, usize)> {
    fn walk(data: &[u8], start: usize, end: usize) -> Option<(usize, usize)> {
        let mut position = start;

        while position + 8 <= end {
            let size = u32::from_be_bytes(data[position..position + 4].try_into().ok()?) as usize;
            let next = position.checked_add(size)?;

            if size < 8 || next > end {
                return None;
            }

            let name = &data[position + 4..position + 8];

            if name == b"esds" {
                return Some((position, next));
            }

            let is_container = name == b"moov"
                || name == b"trak"
                || name == b"mdia"
                || name == b"minf"
                || name == b"stbl";
            let child_start = if is_container {
                Some(position + 8)
            } else if name == b"stsd" {
                Some(position + 16)
            } else if name == b"mp4a" {
                Some(position + 36)
            } else {
                None
            };

            if let Some(child_start) = child_start {
                if let Some(found) = walk(data, child_start, next) {
                    return Some(found);
                }
            }

            position = next;
        }

        None
    }

    walk(output, 0, output.len())
}

fn fix_m4a_esds_sl_config(output: &mut [u8]) {
    // `mp4` 0.14 writes the SLConfigDescriptor body but declares its length as
    // zero. Symphonia trusts the declared length and reads one byte past the
    // descriptor. Correct the length so the generated M4A is standards-compliant.
    let Some((_, box_end)) = find_m4a_esds(output) else {
        return;
    };

    if box_end < 3 || box_end > output.len() {
        return;
    }

    if output[box_end - 3..box_end] == [0x06, 0x00, 0x00] {
        output[box_end - 2] = 0x01;
    }
}

pub(crate) fn encode_m4a(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    let aac = encode_aac(audio)?;
    let payloads = oxideav_aac::latm_writer::strip_adts(&aac);

    if payloads.is_empty() {
        return Err("The AAC encoder did not produce any frames for the M4A file.".to_string());
    }

    let freq_index = mp4_sample_freq_index(audio.sample_rate)?;
    let chan_conf = mp4_channel_config(audio.channels)?;
    let aac_config = mp4::AacConfig {
        bitrate: aac_bitrate(audio.channels),
        profile: mp4::AudioObjectType::AacLowComplexity,
        freq_index,
        chan_conf,
    };
    let track_config = mp4::TrackConfig {
        track_type: mp4::TrackType::Audio,
        timescale: audio.sample_rate,
        language: "und".to_string(),
        media_conf: mp4::MediaConfig::AacConfig(aac_config),
    };
    let mp4_config = mp4::Mp4Config {
        major_brand: mp4::FourCC { value: *b"M4A " },
        minor_version: 512,
        compatible_brands: vec![
            mp4::FourCC { value: *b"M4A " },
            mp4::FourCC { value: *b"isom" },
            mp4::FourCC { value: *b"mp42" },
        ],
        timescale: 1000,
    };

    let mut writer = mp4::Mp4Writer::write_start(
        Cursor::new(Vec::with_capacity(aac.len().saturating_add(4096))),
        &mp4_config,
    )
    .map_err(|error| format!("Could not create the M4A file: {error}"))?;
    writer
        .add_track(&track_config)
        .map_err(|error| format!("Could not write the M4A track: {error}"))?;

    for (index, payload) in payloads.into_iter().enumerate() {
        let sample = mp4::Mp4Sample {
            start_time: index as u64 * 1024,
            duration: 1024,
            rendering_offset: 0,
            is_sync: true,
            bytes: mp4::Bytes::from(payload),
        };
        writer
            .write_sample(1, &sample)
            .map_err(|error| format!("Could not write the M4A audio: {error}"))?;
    }

    writer
        .write_end()
        .map_err(|error| format!("Could not finish the M4A file: {error}"))?;

    let mut output = writer.into_writer().into_inner();
    fix_m4a_esds_sl_config(&mut output);
    Ok(output)
}

fn extended_sample_rate(sample_rate: u32) -> [u8; 10] {
    let exponent = 31 - sample_rate.leading_zeros();
    let mantissa = (sample_rate as u64) << (63 - exponent);
    let exponent_bits = (exponent + 16_383) as u16;
    let mut output = [0u8; 10];

    output[0] = (exponent_bits >> 8) as u8;
    output[1] = exponent_bits as u8;
    output[2..].copy_from_slice(&mantissa.to_be_bytes());
    output
}

pub(crate) fn encode_aiff(audio: &DecodedAudio) -> Result<Vec<u8>, String> {
    if audio.channels == 0 {
        return Err("AIFF output requires at least one channel.".to_string());
    }
    if audio.sample_rate == 0 {
        return Err("AIFF output requires a positive sample rate.".to_string());
    }

    let channels = u16::try_from(audio.channels)
        .map_err(|_| "AIFF output supports at most 65535 channels.".to_string())?;
    let frame_count = audio.samples.len() / audio.channels;
    let data_len = frame_count
        .checked_mul(audio.channels)
        .and_then(|count| count.checked_mul(2))
        .ok_or_else(|| "The AIFF output is too large.".to_string())?;
    let data_len_u32 =
        u32::try_from(data_len).map_err(|_| "The AIFF output is too large.".to_string())?;
    let frame_count =
        u32::try_from(frame_count).map_err(|_| "The AIFF output is too large.".to_string())?;
    let form_size = 46u32
        .checked_add(data_len_u32)
        .ok_or_else(|| "The AIFF output is too large.".to_string())?;
    let ssnd_size = 8u32
        .checked_add(data_len_u32)
        .ok_or_else(|| "The AIFF output is too large.".to_string())?;

    let mut output = Vec::with_capacity(54 + data_len);
    output.extend_from_slice(b"FORM");
    output.extend_from_slice(&form_size.to_be_bytes());
    output.extend_from_slice(b"AIFF");
    output.extend_from_slice(b"COMM");
    output.extend_from_slice(&18u32.to_be_bytes());
    output.extend_from_slice(&channels.to_be_bytes());
    output.extend_from_slice(&frame_count.to_be_bytes());
    output.extend_from_slice(&16u16.to_be_bytes());
    output.extend_from_slice(&extended_sample_rate(audio.sample_rate));
    output.extend_from_slice(b"SSND");
    output.extend_from_slice(&ssnd_size.to_be_bytes());
    output.extend_from_slice(&0u32.to_be_bytes());
    output.extend_from_slice(&0u32.to_be_bytes());

    for &sample in &audio.samples {
        output.extend_from_slice(&sample_to_i16(sample).to_be_bytes());
    }

    Ok(output)
}

pub(crate) fn convert_audio_bytes(
    file_name: &str,
    input: Vec<u8>,
    target: AudioTargetFormat,
) -> Result<Vec<u8>, String> {
    let audio = decode_audio(file_name, input)?;

    match target {
        AudioTargetFormat::Wav => encode_wav(&audio),
        AudioTargetFormat::Flac => encode_flac(&audio),
        AudioTargetFormat::Mp3 => encode_mp3(&audio),
        AudioTargetFormat::Aac => encode_aac(&audio),
        AudioTargetFormat::M4a => encode_m4a(&audio),
        AudioTargetFormat::Aiff => encode_aiff(&audio),
    }
}

fn convert_docx_to_pdf(input: &[u8]) -> Result<Vec<u8>, String> {
    match docxide_pdf::convert_docx_bytes_to_pdf_bytes(input) {
        Ok(bytes) => Ok(bytes),
        Err(primary_error) => dxpdf::convert(input).map_err(|fallback_error| {
            format!(
                "Could not convert the document to PDF: {primary_error}; fallback conversion also failed: {fallback_error}"
            )
        }),
    }
}

fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }

    escaped
}

fn wrap_html_document(title: &str, body_html: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n<title>{}</title>\n<style>body{{font-family:system-ui,-apple-system,sans-serif;line-height:1.6;max-width:760px;margin:2rem auto;padding:0 1rem;color:#18181b}}pre{{background:#f4f4f5;padding:0.875rem;border-radius:6px;overflow-x:auto}}code{{background:#f4f4f5;padding:0.1em 0.3em;border-radius:4px}}blockquote{{border-left:3px solid #d4d4d8;margin:1rem 0;padding:0.25rem 1rem;color:#52525b}}hr{{border:0;border-top:1px solid #e4e4e7;margin:1.5rem 0}}</style>\n</head>\n<body>\n{}\n</body>\n</html>\n",
        escape_html(title),
        body_html
    )
}

fn parse_markdown_heading(line: &str) -> Option<(u8, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();

    if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
        Some((hashes as u8, trimmed[hashes + 1..].trim()))
    } else {
        None
    }
}

fn parse_ordered_list_item(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();

    if digits > 0
        && trimmed.as_bytes().get(digits) == Some(&b'.')
        && trimmed.as_bytes().get(digits + 1) == Some(&b' ')
    {
        Some(trimmed[digits + 2..].trim())
    } else {
        None
    }
}

fn render_inline_markdown_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '`') {
                let code: String = chars[i + 1..i + 1 + end].iter().collect();
                out.push_str("<code>");
                out.push_str(&escape_html(&code));
                out.push_str("</code>");
                i += end + 2;
                continue;
            }
        }

        if chars[i] == '*' && chars.get(i + 1) == Some(&'*') {
            if let Some(end) = (i + 2..chars.len().saturating_sub(1))
                .find(|&idx| chars[idx] == '*' && chars[idx + 1] == '*')
            {
                let inner: String = chars[i + 2..end].iter().collect();
                out.push_str("<strong>");
                out.push_str(&escape_html(&inner));
                out.push_str("</strong>");
                i = end + 2;
                continue;
            }
        }

        if chars[i] == '*' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '*') {
                let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                out.push_str("<em>");
                out.push_str(&escape_html(&inner));
                out.push_str("</em>");
                i += end + 2;
                continue;
            }
        }

        if chars[i] == '[' {
            if let Some(label_end_rel) = chars[i + 1..].iter().position(|&c| c == ']') {
                let label_end = i + 1 + label_end_rel;
                if chars.get(label_end + 1) == Some(&'(') {
                    if let Some(url_end_rel) = chars[label_end + 2..].iter().position(|&c| c == ')')
                    {
                        let url_end = label_end + 2 + url_end_rel;
                        let label: String = chars[i + 1..label_end].iter().collect();
                        let url: String = chars[label_end + 2..url_end].iter().collect();
                        out.push_str("<a href=\"");
                        out.push_str(&escape_html(&url));
                        out.push_str("\">");
                        out.push_str(&escape_html(&label));
                        out.push_str("</a>");
                        i = url_end + 1;
                        continue;
                    }
                }
            }
        }

        match chars[i] {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            ch => out.push(ch),
        }
        i += 1;
    }

    out
}

fn strip_inline_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(label_end_rel) = chars[i + 1..].iter().position(|&c| c == ']') {
                let label_end = i + 1 + label_end_rel;
                if chars.get(label_end + 1) == Some(&'(') {
                    if let Some(url_end_rel) = chars[label_end + 2..].iter().position(|&c| c == ')')
                    {
                        let url_end = label_end + 2 + url_end_rel;
                        for &ch in &chars[i + 1..label_end] {
                            out.push(ch);
                        }
                        i = url_end + 1;
                        continue;
                    }
                }
            }
        }

        if matches!(chars[i], '*' | '`') {
            i += 1;
            continue;
        }

        out.push(chars[i]);
        i += 1;
    }

    out
}

fn markdown_to_html(title: &str, markdown: &str) -> String {
    let mut body = String::new();
    let mut in_code = false;
    let mut in_ul = false;
    let mut in_ol = false;

    let close_lists = |body: &mut String, in_ul: &mut bool, in_ol: &mut bool| {
        if *in_ul {
            body.push_str("</ul>\n");
            *in_ul = false;
        }
        if *in_ol {
            body.push_str("</ol>\n");
            *in_ol = false;
        }
    };

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end_matches('\r');

        if line.trim_start().starts_with("```") {
            close_lists(&mut body, &mut in_ul, &mut in_ol);
            if in_code {
                body.push_str("</code></pre>\n");
                in_code = false;
            } else {
                body.push_str("<pre><code>");
                in_code = true;
            }
            continue;
        }

        if in_code {
            body.push_str(&escape_html(line));
            body.push('\n');
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            close_lists(&mut body, &mut in_ul, &mut in_ol);
            continue;
        }

        if matches!(trimmed, "---" | "***" | "___") {
            close_lists(&mut body, &mut in_ul, &mut in_ol);
            body.push_str("<hr />\n");
            continue;
        }

        if let Some((level, content)) = parse_markdown_heading(line) {
            close_lists(&mut body, &mut in_ul, &mut in_ol);
            body.push_str(&format!(
                "<h{level}>{}</h{level}>\n",
                render_inline_markdown_html(content)
            ));
            continue;
        }

        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if in_ol {
                body.push_str("</ol>\n");
                in_ol = false;
            }
            if !in_ul {
                body.push_str("<ul>\n");
                in_ul = true;
            }
            body.push_str(&format!("<li>{}</li>\n", render_inline_markdown_html(item)));
            continue;
        }

        if let Some(item) = parse_ordered_list_item(line) {
            if in_ul {
                body.push_str("</ul>\n");
                in_ul = false;
            }
            if !in_ol {
                body.push_str("<ol>\n");
                in_ol = true;
            }
            body.push_str(&format!("<li>{}</li>\n", render_inline_markdown_html(item)));
            continue;
        }

        if let Some(quote) = trimmed.strip_prefix("> ") {
            close_lists(&mut body, &mut in_ul, &mut in_ol);
            body.push_str(&format!(
                "<blockquote>{}</blockquote>\n",
                render_inline_markdown_html(quote)
            ));
            continue;
        }

        close_lists(&mut body, &mut in_ul, &mut in_ol);
        body.push_str(&format!("<p>{}</p>\n", render_inline_markdown_html(trimmed)));
    }

    if in_code {
        body.push_str("</code></pre>\n");
    }
    close_lists(&mut body, &mut in_ul, &mut in_ol);

    wrap_html_document(title, &body)
}

fn markdown_to_plain_text(markdown: &str) -> String {
    let mut lines = Vec::new();

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end_matches('\r');

        if line.trim_start().starts_with("```") {
            continue;
        }

        if let Some((_, content)) = parse_markdown_heading(line) {
            lines.push(strip_inline_markdown(content));
        } else if let Some(item) = line
            .trim_start()
            .strip_prefix("- ")
            .or_else(|| line.trim_start().strip_prefix("* "))
        {
            lines.push(format!("- {}", strip_inline_markdown(item)));
        } else if let Some(quote) = line.trim_start().strip_prefix("> ") {
            lines.push(strip_inline_markdown(quote));
        } else {
            lines.push(strip_inline_markdown(line));
        }
    }

    lines.join("\n")
}

fn text_to_html(title: &str, text: &str) -> String {
    let mut body = String::new();

    for paragraph in text.replace("\r\n", "\n").split("\n\n") {
        let trimmed = paragraph.trim();
        if trimmed.is_empty() {
            continue;
        }
        body.push_str("<p>");
        body.push_str(&escape_html(trimmed).replace('\n', "<br />\n"));
        body.push_str("</p>\n");
    }

    if body.is_empty() {
        body.push_str("<p></p>\n");
    }

    wrap_html_document(title, &body)
}

fn build_docx_from_plain_text(text: &str) -> Vec<u8> {
    let mut builder = rwml::DocBuilder::new();

    for line in text.replace("\r\n", "\n").lines() {
        builder = builder.paragraph(line);
    }

    rwml::write_docx(&builder.build())
}

fn build_docx_from_markdown(markdown: &str) -> Vec<u8> {
    let mut builder = rwml::DocBuilder::new();
    let mut in_code = false;

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end_matches('\r');

        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }

        if in_code {
            builder = builder.paragraph(line);
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some((level, content)) = parse_markdown_heading(line) {
            builder = builder.heading(level.min(6), &strip_inline_markdown(content));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            builder = builder.paragraph(&format!("• {}", strip_inline_markdown(item)));
        } else if let Some(item) = parse_ordered_list_item(line) {
            builder = builder.paragraph(&strip_inline_markdown(item));
        } else if let Some(quote) = trimmed.strip_prefix("> ") {
            builder = builder.paragraph(&strip_inline_markdown(quote));
        } else {
            builder = builder.paragraph(&strip_inline_markdown(trimmed));
        }
    }

    rwml::write_docx(&builder.build())
}

fn decode_html_entities(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(amp) = rest.find('&') {
        result.push_str(&rest[..amp]);
        let after = &rest[amp..];

        if let Some(semi) = after.find(';') {
            let entity = &after[1..semi];
            let decoded = match entity {
                "amp" => Some("&".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" | "#39" => Some("'".to_string()),
                "nbsp" => Some(" ".to_string()),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|ch| ch.to_string())
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|ch| ch.to_string()),
                _ => None,
            };

            if let Some(decoded) = decoded {
                result.push_str(&decoded);
                rest = &after[semi + 1..];
                continue;
            }
        }

        result.push('&');
        rest = &after[1..];
    }

    result.push_str(rest);
    result
}

fn html_to_text_and_markdown(html: &str, as_markdown: bool) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let mut skip_depth = 0usize;
    let mut tag_buf = String::new();
    let mut text_buf = String::new();

    let flush_text = |text_buf: &mut String, out: &mut String, skip_depth: usize| {
        if skip_depth == 0 && !text_buf.is_empty() {
            out.push_str(&decode_html_entities(text_buf));
        }
        text_buf.clear();
    };

    for ch in html.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag_raw = tag_buf.trim();
                let is_closing = tag_raw.starts_with('/');
                let name = tag_raw
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches('/')
                    .to_ascii_lowercase();

                if name == "script" || name == "style" || name == "head" {
                    if is_closing {
                        skip_depth = skip_depth.saturating_sub(1);
                    } else if !tag_raw.ends_with('/') {
                        skip_depth += 1;
                    }
                } else if skip_depth == 0 {
                    match name.as_str() {
                        "br" => out.push('\n'),
                        "p" | "div" | "section" | "article" | "tr" | "pre" => {
                            if is_closing {
                                out.push_str("\n\n");
                            }
                        }
                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                            if is_closing {
                                out.push_str("\n\n");
                            } else if as_markdown {
                                let level = name[1..].parse::<usize>().unwrap_or(1);
                                if !out.is_empty() && !out.ends_with('\n') {
                                    out.push('\n');
                                }
                                for _ in 0..level {
                                    out.push('#');
                                }
                                out.push(' ');
                            }
                        }
                        "li" => {
                            if is_closing {
                                out.push('\n');
                            } else {
                                out.push_str("- ");
                            }
                        }
                        "hr" if as_markdown => {
                            out.push_str("\n---\n");
                        }
                        _ => {}
                    }
                }

                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            flush_text(&mut text_buf, &mut out, skip_depth);
            in_tag = true;
        } else {
            text_buf.push(ch);
        }
    }

    flush_text(&mut text_buf, &mut out, skip_depth);

    // Normalize excessive blank lines.
    let mut cleaned = Vec::new();
    let mut consecutive_empty = 0usize;
    for line in out.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            consecutive_empty += 1;
            if consecutive_empty <= 1 {
                cleaned.push("");
            }
        } else {
            consecutive_empty = 0;
            cleaned.push(trimmed);
        }
    }

    cleaned.join("\n").trim().to_string()
}

pub(crate) fn format_pdf_pages_as_document(
    file_name: &str,
    pages: &[(usize, String)],
    target: DocumentTargetFormat,
) -> Result<Vec<u8>, String> {
    let title = Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Document");

    match target {
        DocumentTargetFormat::Txt => {
            let text = pages
                .iter()
                .map(|(_, content)| content.trim())
                .filter(|content| !content.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n");
            Ok(text.into_bytes())
        }
        DocumentTargetFormat::Markdown => {
            let mut md = String::new();
            for (index, (page_number, content)) in pages.iter().enumerate() {
                if index > 0 {
                    md.push_str("\n\n");
                }
                md.push_str(&format!("## Page {page_number}\n\n{}", content.trim()));
            }
            Ok(md.into_bytes())
        }
        DocumentTargetFormat::Html => {
            let mut body = String::new();
            for (page_number, content) in pages {
                body.push_str(&format!("<section>\n<h2>Page {page_number}</h2>\n"));
                for paragraph in content.replace("\r\n", "\n").split("\n\n") {
                    let trimmed = paragraph.trim();
                    if !trimmed.is_empty() {
                        body.push_str("<p>");
                        body.push_str(&escape_html(trimmed).replace('\n', "<br />\n"));
                        body.push_str("</p>\n");
                    }
                }
                body.push_str("</section>\n");
            }
            Ok(wrap_html_document(title, &body).into_bytes())
        }
        DocumentTargetFormat::Docx => {
            let mut builder = rwml::DocBuilder::new();
            for (page_number, content) in pages {
                builder = builder.heading(2, &format!("Page {page_number}"));
                for line in content.replace("\r\n", "\n").lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        builder = builder.paragraph(trimmed);
                    }
                }
            }
            Ok(rwml::write_docx(&builder.build()))
        }
        DocumentTargetFormat::Pdf => Err("PDF cannot be converted to PDF.".to_string()),
    }
}

pub(crate) fn convert_document_bytes(
    file_name: &str,
    input: &[u8],
    target: DocumentTargetFormat,
) -> Result<Vec<u8>, String> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let title = Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Document");

    if extension.eq_ignore_ascii_case("txt") {
        let text = String::from_utf8_lossy(input);
        return match target {
            DocumentTargetFormat::Markdown => Ok(text.replace("\r\n", "\n").into_bytes()),
            DocumentTargetFormat::Html => Ok(text_to_html(title, &text).into_bytes()),
            DocumentTargetFormat::Txt => Ok(text.into_owned().into_bytes()),
            DocumentTargetFormat::Docx => Ok(build_docx_from_plain_text(&text)),
            DocumentTargetFormat::Pdf => convert_docx_to_pdf(&build_docx_from_plain_text(&text)),
        };
    }

    if extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown") {
        let markdown = String::from_utf8_lossy(input);
        return match target {
            DocumentTargetFormat::Txt => Ok(markdown_to_plain_text(&markdown).into_bytes()),
            DocumentTargetFormat::Html => Ok(markdown_to_html(title, &markdown).into_bytes()),
            DocumentTargetFormat::Markdown => Ok(markdown.into_owned().into_bytes()),
            DocumentTargetFormat::Docx => Ok(build_docx_from_markdown(&markdown)),
            DocumentTargetFormat::Pdf => convert_docx_to_pdf(&build_docx_from_markdown(&markdown)),
        };
    }

    if extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm") {
        let html = String::from_utf8_lossy(input);
        return match target {
            DocumentTargetFormat::Txt => Ok(html_to_text_and_markdown(&html, false).into_bytes()),
            DocumentTargetFormat::Markdown => {
                Ok(html_to_text_and_markdown(&html, true).into_bytes())
            }
            DocumentTargetFormat::Docx => {
                let text = html_to_text_and_markdown(&html, true);
                Ok(build_docx_from_markdown(&text))
            }
            DocumentTargetFormat::Pdf => {
                let text = html_to_text_and_markdown(&html, true);
                convert_docx_to_pdf(&build_docx_from_markdown(&text))
            }
            DocumentTargetFormat::Html => Ok(html.into_owned().into_bytes()),
        };
    }

    match target {
        DocumentTargetFormat::Pdf => {
            if extension.eq_ignore_ascii_case("docx") {
                convert_docx_to_pdf(input)
            } else {
                let document = rwml::Document::open(input)
                    .map_err(|error| format!("Could not open the document: {error}"))?;
                let docx = document.to_docx();
                convert_docx_to_pdf(&docx)
            }
        }
        DocumentTargetFormat::Docx => {
            let document = rwml::Document::open(input)
                .map_err(|error| format!("Could not open the document: {error}"))?;
            Ok(document.to_docx())
        }
        DocumentTargetFormat::Markdown => {
            let document = rwml::Document::open(input)
                .map_err(|error| format!("Could not open the document: {error}"))?;
            Ok(document.to_markdown().into_bytes())
        }
        DocumentTargetFormat::Html => {
            let document = rwml::Document::open(input)
                .map_err(|error| format!("Could not open the document: {error}"))?;
            Ok(document.to_html().into_bytes())
        }
        DocumentTargetFormat::Txt => {
            let document = rwml::Document::open(input)
                .map_err(|error| format!("Could not open the document: {error}"))?;
            Ok(document.text().into_bytes())
        }
    }
}

pub fn convert_file(input_path: &str, target_ext: &str) -> Result<String, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err(format!("Source file does not exist: {input_path}"));
    }

    let extension = input
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or_else(|| format!("Unsupported source file: {input_path}"))?;

    let source_kind = classify_extension(extension)
        .ok_or_else(|| format!("Unsupported source format: .{extension}"))?;

    let file_name = input
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("Invalid source file name: {input_path}"))?;

    let (output_bytes, out_extension) = match source_kind {
        SourceKind::Image => {
            let target = parse_image_target(target_ext)?;
            let data = std::fs::read(&input)
                .map_err(|error| format!("Failed to read source file: {error}"))?;
            (
                convert_image_bytes(file_name, &data, target)?,
                target.extension(),
            )
        }
        SourceKind::Audio => {
            let target = parse_audio_target(target_ext)?;
            let data = std::fs::read(&input)
                .map_err(|error| format!("Failed to read source file: {error}"))?;
            (
                convert_audio_bytes(file_name, data, target)?,
                target.extension(),
            )
        }
        SourceKind::Document => {
            let target = parse_document_target(target_ext)?;
            let data = std::fs::read(&input)
                .map_err(|error| format!("Failed to read source file: {error}"))?;
            (
                convert_document_bytes(file_name, &data, target)?,
                target.extension(),
            )
        }
        SourceKind::Pdf => {
            return Err("PDF files require page selection before conversion.".to_string());
        }
    };

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let output_name = output_file_name(file_name, out_extension);
    let output_path = unique_output_path(parent, &output_name);

    std::fs::write(&output_path, &output_bytes)
        .map_err(|error| format!("Failed to write converted file: {error}"))?;

    Ok(output_path.to_string_lossy().into_owned())
}
