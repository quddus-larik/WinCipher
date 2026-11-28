import {conversionFilesData} from "@/config/data";
import {getFileExtension, isPdfFile} from "@/lib/file-utils";

export {getFileExtension, isPdfFile};

const supportedTargetFormats = new Set(["PNG", "JPG/JPEG"]);

const pdfConversions = conversionFilesData.conversions.document;

export function getPdfFormat(file: File) {
    return isPdfFile(file) ? "PDF" : null;
}

export function getPdfConversionOptions(sourceFormat: string) {
    return (pdfConversions.find(
        (conversion) => conversion.source_format === sourceFormat,
    )?.possible_conversions ?? []).filter((format) => supportedTargetFormats.has(format));
}
