const allAudioTargets = ["WAV", "FLAC", "MP3", "AAC", "M4A", "AIFF"];
const allImageFormats = [
    "PNG",
    "JPG/JPEG",
    "WEBP",
    "BMP",
    "GIF",
    "TIFF",
    "ICO",
    "TGA",
    "QOI",
    "PNM",
    "HDR",
    "FF",
];

function imageTargetsExcept(source: string) {
    return [...allImageFormats.filter((format) => format !== source), "PDF"];
}

export const conversionFilesData = {
    "conversions": {
        "audio": [
            {
                "source_format": "MP1",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MP2",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MP3",
                "possible_conversions": ["WAV", "FLAC", "AAC", "M4A", "AIFF"]
            },
            {
                "source_format": "WAV",
                "possible_conversions": ["FLAC", "MP3", "AAC", "M4A", "AIFF"]
            },
            {
                "source_format": "FLAC",
                "possible_conversions": ["WAV", "MP3", "AAC", "M4A", "AIFF"]
            },
            {
                "source_format": "AAC",
                "possible_conversions": ["WAV", "FLAC", "MP3", "M4A", "AIFF"]
            },
            {
                "source_format": "M4A",
                "possible_conversions": ["WAV", "FLAC", "MP3", "AAC", "AIFF"]
            },
            {
                "source_format": "M4B",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "OGG",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "AIFF",
                "possible_conversions": ["WAV", "FLAC", "MP3", "AAC", "M4A"]
            },
            {
                "source_format": "CAF",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MKA",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MP4",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "M4V",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MOV",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MKV",
                "possible_conversions": allAudioTargets
            }
        ],
        "document": [
            {
                "source_format": "DOC",
                "possible_conversions": ["DOCX", "MARKDOWN", "HTML", "TXT", "PDF"]
            },
            {
                "source_format": "DOCX",
                "possible_conversions": ["MARKDOWN", "HTML", "TXT", "PDF"]
            },
            {
                "source_format": "TXT",
                "possible_conversions": ["MARKDOWN", "HTML", "DOCX", "PDF"]
            },
            {
                "source_format": "MARKDOWN",
                "possible_conversions": ["TXT", "HTML", "DOCX", "PDF"]
            },
            {
                "source_format": "HTML",
                "possible_conversions": ["TXT", "MARKDOWN", "DOCX", "PDF"]
            },
            {
                "source_format": "PDF",
                "possible_conversions": ["PNG", "JPG/JPEG", "WEBP", "BMP", "GIF", "TIFF", "TGA", "QOI", "TXT", "MARKDOWN", "HTML", "DOCX"]
            }
        ],
        "video": [
            {
                "source_format": "MP4",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "M4V",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MOV",
                "possible_conversions": allAudioTargets
            },
            {
                "source_format": "MKV",
                "possible_conversions": allAudioTargets
            }
        ],
        "image": allImageFormats.map((source_format) => ({
            source_format,
            possible_conversions: imageTargetsExcept(source_format),
        }))
    }
};
