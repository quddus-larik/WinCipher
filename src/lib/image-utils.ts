import {conversionFilesData} from "@/config/data";
import {getFileExtension, isImageFile} from "@/lib/file-utils";

export {getFileExtension, isImageFile};

const supportedTargetFormats = new Set([
    "PNG", "JPG/JPEG", "WEBP", "BMP", "GIF", "TIFF", "ICO", "TGA", "QOI", "PNM", "HDR", "FF", "PDF",
]);

const imageFormatAliases: Record<string, string> = {
    png: "PNG",
    jpg: "JPG/JPEG",
    jpeg: "JPG/JPEG",
    jfif: "JPG/JPEG",
    webp: "WEBP",
    bmp: "BMP",
    gif: "GIF",
    tif: "TIFF",
    tiff: "TIFF",
    ico: "ICO",
    tga: "TGA",
    qoi: "QOI",
    pnm: "PNM",
    ppm: "PNM",
    pgm: "PNM",
    pbm: "PNM",
    pam: "PNM",
    hdr: "HDR",
    ff: "FF",
    heic: "HEIC",
    heif: "HEIC",
};

const imageConversionOptionsByFormat = new Map<string, string[]>(
    conversionFilesData.conversions.image.map((conversion) => [
        conversion.source_format,
        conversion.possible_conversions.filter((format) => supportedTargetFormats.has(format)),
    ]),
);

const emptyConversionOptions: string[] = [];

export function getImageFormat(file: File) {
    if (!isImageFile(file)) return null;

    const extension = getFileExtension(file.name);
    const alias = imageFormatAliases[extension];

    if (alias) {
        return alias;
    }

    if (extension) {
        return extension.toUpperCase();
    }

    const mimeSubtype = file.type.split("/")[1]?.split("+")[0];
    return mimeSubtype ? mimeSubtype.toUpperCase() : null;
}

export function getImageConversionOptions(sourceFormat: string) {
    return imageConversionOptionsByFormat.get(sourceFormat) ?? emptyConversionOptions;
}
