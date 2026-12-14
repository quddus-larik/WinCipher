import {conversionFilesData} from "@/config/data";
import {getFileExtension, isImageFile} from "@/lib/file-utils";

export {getFileExtension, isImageFile};

const supportedTargetFormats = new Set([
    "PNG", "JPG/JPEG", "WEBP", "BMP", "GIF", "TIFF", "ICO", "AVIF",
]);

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

    if (extension === "jpg" || extension === "jpeg" || extension === "jfif") {
        return "JPG/JPEG";
    }

    if (extension === "heic" || extension === "heif") {
        return "HEIC";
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
