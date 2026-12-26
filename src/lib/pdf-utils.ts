import {conversionFilesData} from "@/config/data";
import {getFileExtension, isPdfFile} from "@/lib/file-utils";

export {getFileExtension, isPdfFile};

const pdfImageTargets = new Set([
    "PNG", "JPG/JPEG", "WEBP", "BMP", "GIF", "TIFF", "TGA", "QOI",
]);

const pdfDocumentTargets = new Set([
    "TXT", "MARKDOWN", "HTML", "DOCX",
]);

const supportedTargetFormats = new Set([
    ...pdfImageTargets,
    ...pdfDocumentTargets,
]);

const pdfConversionOptionsByFormat = new Map<string, string[]>(
    conversionFilesData.conversions.document.map((conversion) => [
        conversion.source_format,
        conversion.possible_conversions.filter((format) => supportedTargetFormats.has(format)),
    ]),
);

const emptyConversionOptions: string[] = [];

export function getPdfFormat(file: File) {
    return isPdfFile(file) ? "PDF" : null;
}

export function getPdfConversionOptions(sourceFormat: string) {
    return pdfConversionOptionsByFormat.get(sourceFormat) ?? emptyConversionOptions;
}

export function isPdfDocumentTarget(target: string | null) {
    return target !== null && pdfDocumentTargets.has(target);
}

export function isPdfImageTarget(target: string | null) {
    return target !== null && pdfImageTargets.has(target);
}
