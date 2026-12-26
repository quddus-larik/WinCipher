import {conversionFilesData} from "@/config/data";
import {getFileExtension, isDocumentFile} from "@/lib/file-utils";

export {isDocumentFile};

const supportedTargetFormats = new Set(["DOCX", "MARKDOWN", "HTML", "TXT", "PDF"]);

const documentConversionOptionsByFormat = new Map<string, string[]>(
    conversionFilesData.conversions.document.map((conversion) => [
        conversion.source_format,
        conversion.possible_conversions.filter(
            (format) => supportedTargetFormats.has(format) && format !== conversion.source_format,
        ),
    ]),
);

const emptyConversionOptions: string[] = [];

const documentFormatAliases: Record<string, string> = {
    doc: "DOC",
    docx: "DOCX",
    txt: "TXT",
    md: "MARKDOWN",
    markdown: "MARKDOWN",
    html: "HTML",
    htm: "HTML",
};

export function getDocumentFormat(file: File) {
    if (!isDocumentFile(file)) return null;

    const extension = getFileExtension(file.name);
    const extensionFormat = documentFormatAliases[extension];

    if (extensionFormat) return extensionFormat;

    if (file.type === "application/msword") return "DOC";
    if (file.type === "application/vnd.openxmlformats-officedocument.wordprocessingml.document") {
        return "DOCX";
    }
    if (file.type === "text/plain") return "TXT";
    if (file.type === "text/markdown") return "MARKDOWN";
    if (file.type === "text/html") return "HTML";

    return null;
}

export function getDocumentConversionOptions(sourceFormat: string) {
    return documentConversionOptionsByFormat.get(sourceFormat) ?? emptyConversionOptions;
}
