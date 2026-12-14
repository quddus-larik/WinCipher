import {conversionFilesData} from "@/config/data";
import {getFileExtension, isPdfFile} from "@/lib/file-utils";

export {getFileExtension, isPdfFile};

const supportedTargetFormats = new Set(["PNG", "JPG/JPEG"]);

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
