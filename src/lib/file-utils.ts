const imageFileExtensions = new Set([
    "png", "jpg", "jpeg", "jfif", "webp", "heic", "heif",
    "gif", "bmp", "tif", "tiff", "svg", "ico",
    "tga", "pnm", "ppm", "pgm", "pbm", "pam", "qoi", "hdr", "ff",
]);

const audioFileExtensions = new Set([
    "mp1", "mp2", "mp3", "wav", "wave", "flac", "aac", "m4a", "m4b", "mp4a",
    "ogg", "oga", "aiff", "aif", "aifc", "caf", "mka",
    "mp4", "m4v", "mov", "mkv",
]);

const documentFileExtensions = new Set([
    "doc", "docx", "txt", "md", "markdown", "html", "htm",
]);

const pdfFileExtensions = new Set(["pdf"]);

const documentMimeTypes = new Set([
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "text/plain",
    "text/markdown",
    "text/html",
]);

export function getFileExtension(fileName: string) {
    const lastDotIndex = fileName.lastIndexOf(".");
    return lastDotIndex > 0 ? fileName.slice(lastDotIndex + 1).toLowerCase() : "";
}

export function isImageFile(file: File) {
    return file.type.startsWith("image/") || imageFileExtensions.has(getFileExtension(file.name));
}

export function isAudioFile(file: File) {
    return file.type.startsWith("audio/")
        || file.type === "video/mp4"
        || file.type === "video/quicktime"
        || file.type === "video/x-matroska"
        || audioFileExtensions.has(getFileExtension(file.name));
}

export function isDocumentFile(file: File) {
    return documentMimeTypes.has(file.type)
        || documentFileExtensions.has(getFileExtension(file.name));
}

export function isPdfFile(file: File) {
    return file.type === "application/pdf" || pdfFileExtensions.has(getFileExtension(file.name));
}

export function isSupportedFile(file: File) {
    const extension = getFileExtension(file.name);
    const type = file.type;

    return type.startsWith("image/")
        || imageFileExtensions.has(extension)
        || type.startsWith("audio/")
        || type === "video/mp4"
        || type === "video/quicktime"
        || type === "video/x-matroska"
        || audioFileExtensions.has(extension)
        || documentMimeTypes.has(type)
        || documentFileExtensions.has(extension)
        || type === "application/pdf"
        || pdfFileExtensions.has(extension);
}
