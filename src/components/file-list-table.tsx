import {memo, useCallback, useEffect, useMemo, useRef, useState} from "react";
import type {DragEvent} from "react";
import type {Key} from "react-aria-components";
import {invoke, isTauri} from "@tauri-apps/api/core";
import {Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TableFooter} from "@/components/ui/table";
import {
    Avatar,
    AvatarFallback,
} from "@/components/ui/avatar";
import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
} from "@/components/ui/combobox";
import {Progress} from "@/components/ui/progress"
import {Badge} from "@/components/ui/badge"
import {HugeiconsIcon} from '@hugeicons/react';
import {ArrowRight02Icon, Cancel01Icon, CheckIcon} from '@hugeicons/core-free-icons';
import {Button} from "@/components/ui/button.tsx";
import {getImageConversionOptions, getImageFormat, isImageFile} from "@/lib/image-utils";
import {getAudioConversionOptions, getAudioFormat} from "@/lib/audio-utils";
import {getDocumentConversionOptions, getDocumentFormat} from "@/lib/document-utils";
import {getPdfConversionOptions, getPdfFormat, isPdfDocumentTarget} from "@/lib/pdf-utils";
import {isAudioFile, isDocumentFile, isPdfFile, isSupportedFile} from "@/lib/file-utils";
import type {PdfDocumentInfo} from "@/components/ui/windows/pdf-page-picker-window";


type FileListTableProps = {
    files: File[];
    onRemove?: (file: File) => void;
    onBusyChange?: (busy: boolean) => void;
};

type ConversionStatus = "idle" | "converting" | "converted" | "error";

type RowConversion = {
    target: string | null;
    status: ConversionStatus;
    progress: number;
    pdfToken: string | null;
    selectedPages: number[];
    outputIds: string[];
    outputNames: string[];
    saving: boolean;
    savedPaths: string[];
    error: string | null;
};

type ConvertedFile = {
    id: string;
    fileName: string;
    size: number;
};

const emptyRow: RowConversion = {
    target: null,
    status: "idle",
    progress: 0,
    pdfToken: null,
    selectedPages: [],
    outputIds: [],
    outputNames: [],
    saving: false,
    savedPaths: [],
    error: null,
};

const sizeUnits = ["B", "KB", "MB", "GB", "TB"];
const sizeFormatter = new Intl.NumberFormat("en", {maximumFractionDigits: 1});
const checkIcon = <HugeiconsIcon size={18} icon={CheckIcon}/>;
const arrowRightIcon = <HugeiconsIcon size={16} icon={ArrowRight02Icon}/>;
const cancelIcon = <HugeiconsIcon icon={Cancel01Icon} size={16}/>;
const tableHeader = (
    <TableHeader>
        <TableHead isRowHeader>Name</TableHead>
        <TableHead>Convert</TableHead>
        <TableHead className="text-right">Size</TableHead>
        <TableHead className="text-right">Actions</TableHead>
    </TableHeader>
);

function ignoreError() {
}

function preventDragStart(event: DragEvent<HTMLImageElement>) {
    event.preventDefault();
}

function renderEmptyFormats() {
    return <ComboboxEmpty>No formats found.</ComboboxEmpty>;
}

function formatFileSize(bytes: number) {
    let size = bytes;
    let unitIndex = 0;

    while (size >= 1024 && unitIndex < sizeUnits.length - 1) {
        size /= 1024;
        unitIndex += 1;
    }

    return `${sizeFormatter.format(size)} ${sizeUnits[unitIndex]}`;
}

function getFileType(file: File) {
    if (file.type) return file.type;

    const extension = file.name.split(".").pop();
    return extension && extension !== file.name ? extension.toUpperCase() : "Unknown";
}

function createId() {
    if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
        return crypto.randomUUID();
    }

    return `${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

const fileIds = new WeakMap<File, string>();

function getFileId(file: File) {
    let id = fileIds.get(file);

    if (!id) {
        id = createId();
        fileIds.set(file, id);
    }

    return id;
}

function getErrorMessage(error: unknown, fallback: string) {
    if (typeof error === "string") return error;
    if (error instanceof Error) return error.message;
    return fallback;
}

function readFileAsBase64(file: File, onProgress: (percent: number) => void) {
    return new Promise<string>((resolve, reject) => {
        const reader = new FileReader();

        reader.onprogress = (event) => {
            if (event.lengthComputable && event.total > 0) {
                onProgress(Math.round((event.loaded / event.total) * 100));
            }
        };

        reader.onload = () => {
            const result = reader.result;

            if (typeof result !== "string") {
                reject(new Error("Could not read the file."));
                return;
            }

            const separator = result.indexOf(",");
            resolve(separator === -1 ? result : result.slice(separator + 1));
        };

        reader.onerror = () => reject(reader.error ?? new Error("Could not read the file."));
        reader.readAsDataURL(file);
    });
}

const maxFileNameLength = 32;

function truncateFileName(fileName: string) {
    if (fileName.length <= maxFileNameLength) return fileName;

    const lastDotIndex = fileName.lastIndexOf(".");
    const hasExtension = lastDotIndex > 0;
    const extension = hasExtension ? fileName.slice(lastDotIndex) : "";
    const baseName = hasExtension ? fileName.slice(0, lastDotIndex) : fileName;

    if (extension.length >= maxFileNameLength - 1) {
        return `${fileName.slice(0, maxFileNameLength - 1)}…`;
    }

    const visibleBaseLength = Math.max(1, maxFileNameLength - extension.length - 1);
    return `${baseName.slice(0, visibleBaseLength)}…${extension}`;
}

function resolveConversionMetadata(file: File) {
    const pdfFormat = getPdfFormat(file);
    const imageFormat = pdfFormat ? null : getImageFormat(file);
    const audioFormat = pdfFormat || imageFormat ? null : getAudioFormat(file);
    const documentFormat = pdfFormat || imageFormat || audioFormat ? null : getDocumentFormat(file);
    const sourceFormat = pdfFormat ?? imageFormat ?? audioFormat ?? documentFormat;

    if (!sourceFormat) {
        return {sourceFormat: null, isPdf: false, options: [] as string[], fallbackLabel: getFileType(file)};
    }

    const options = pdfFormat
        ? getPdfConversionOptions(pdfFormat)
        : imageFormat
            ? getImageConversionOptions(imageFormat)
            : audioFormat
                ? getAudioConversionOptions(audioFormat)
                : documentFormat
                    ? getDocumentConversionOptions(documentFormat)
                    : [];

    return {
        sourceFormat,
        isPdf: Boolean(pdfFormat),
        options,
        fallbackLabel: sourceFormat,
    };
}

const FilePreview = memo(function FilePreview({file}: { file: File }) {
    const [previewUrl, setPreviewUrl] = useState<string | null>(null);
    const [hasError, setHasError] = useState(false);

    useEffect(() => {
        setHasError(false);

        if (!isImageFile(file)) {
            setPreviewUrl(null);
            return;
        }

        const objectUrl = URL.createObjectURL(file);
        setPreviewUrl(objectUrl);

        return () => URL.revokeObjectURL(objectUrl);
    }, [file]);

    const handleError = useCallback(() => setHasError(true), []);

    if (previewUrl && !hasError) {
        return (
            <img
                src={previewUrl}
                alt={file.name}
                className={"h-8 w-auto rounded-sm object-contain select-none"}
                draggable={false}
                onDragStart={preventDragStart}
                onError={handleError}
            />
        );
    }

    const fallbackLabel = isPdfFile(file)
        ? "PDF"
        : isAudioFile(file)
            ? "AU"
            : isDocumentFile(file)
                ? "DOC"
                : "CN";

    return (
        <Avatar>
            <AvatarFallback className={"rounded-sm"}>
                {fallbackLabel}
            </AvatarFallback>
        </Avatar>
    );
});

const FileNameCellContent = memo(function FileNameCellContent({
                                                                  file,
                                                                  isCompleted,
                                                                  progress,
                                                                  error,
                                                              }: {
    file: File;
    isCompleted: boolean;
    progress: number;
    error: string | null;
}) {
    const truncatedName = useMemo(() => truncateFileName(file.name), [file.name]);

    return (
        <>
            <FilePreview file={file}/>
            <div className={"flex min-w-0 flex-col gap-1"}>
                <span title={file.name} className={"flex gap-1 items-center"}>
                    {truncatedName}
                    {isCompleted ? checkIcon : null}
                </span>
                <div className={"flex items-center gap-1.5"}>
                    <Progress
                        aria-label={`${file.name} conversion progress`}
                        value={progress}
                        className="w-24"
                    />
                </div>
                {error ? (
                    <span
                        className={"max-w-40 truncate text-[10px] text-destructive"}
                        title={error}
                    >
                        {error}
                    </span>
                ) : null}
            </div>
        </>
    );
});

const ConvertCell = memo(function ConvertCell({
                                                  file,
                                                  fileId,
                                                  target,
                                                  disabled,
                                                  selectedPageCount,
                                                  onTargetChange,
                                                  onSelectPages,
                                              }: {
    file: File;
    fileId: string;
    target: string | null;
    disabled: boolean;
    selectedPageCount: number;
    onTargetChange: (fileId: string, target: string | null) => void;
    onSelectPages: (file: File, fileId: string) => void;
}) {
    const {sourceFormat, isPdf, options, fallbackLabel} = useMemo(
        () => resolveConversionMetadata(file),
        [file],
    );

    const handleSelectionChange = useCallback((key: Key | null) => {
        onTargetChange(fileId, key == null ? null : String(key));
    }, [fileId, onTargetChange]);

    const handleSelectPagesPress = useCallback(() => {
        onSelectPages(file, fileId);
    }, [file, fileId, onSelectPages]);

    if (!sourceFormat || options.length === 0) {
        return <span>{fallbackLabel}</span>;
    }

    return (
        <div className={"flex items-center gap-2"}>
            <Badge className={"rounded-sm"} variant={"secondary"}>{sourceFormat}</Badge>
            {arrowRightIcon}
            <Combobox
                allowsEmptyCollection
                aria-label={`Convert ${sourceFormat} to`}
                selectedKey={target}
                onSelectionChange={handleSelectionChange}
                isDisabled={disabled}
            >
                <ComboboxInput placeholder={"Convert to"} className={"w-22"} disabled={disabled}/>
                <ComboboxContent>
                    <ComboboxList renderEmptyState={renderEmptyFormats}>
                        {options.map((option) => (
                            <ComboboxItem key={option} id={option}>
                                {option}
                            </ComboboxItem>
                        ))}
                    </ComboboxList>
                </ComboboxContent>
            </Combobox>
            {isPdf ? (
                <Button
                    variant={"secondary"}
                    isDisabled={disabled}
                    onPress={handleSelectPagesPress}
                    aria-label={selectedPageCount > 0
                        ? `${selectedPageCount} PDF page${selectedPageCount === 1 ? "" : "s"} selected`
                        : "Select the PDF pages to export"}
                >
                    Select Pages
                </Button>
            ) : null}
        </div>
    );
});

const FileSizeText = memo(function FileSizeText({size}: { size: number }) {
    return <>{formatFileSize(size)}</>;
});

const ActionsCellContent = memo(function ActionsCellContent({
                                                                file,
                                                                fileId,
                                                                status,
                                                                saving,
                                                                hasTarget,
                                                                hasOutputs,
                                                                isBusy,
                                                                onConvert,
                                                                onSave,
                                                                onRemove,
                                                            }: {
    file: File;
    fileId: string;
    status: ConversionStatus;
    saving: boolean;
    hasTarget: boolean;
    hasOutputs: boolean;
    isBusy: boolean;
    onConvert: (file: File) => void;
    onSave: (fileId: string) => void;
    onRemove: (file: File) => void;
}) {
    const isConverted = status === "converted";
    const actionLabel = status === "converting"
        ? "Converting…"
        : saving
            ? "Saving…"
            : isConverted
                ? "Save"
                : "Convert";
    const actionDisabled = isBusy || (isConverted
        ? !hasOutputs
        : !hasTarget || !isSupportedFile(file));

    const handleActionPress = useCallback(() => {
        if (isConverted) {
            onSave(fileId);
        } else {
            onConvert(file);
        }
    }, [file, fileId, isConverted, onConvert, onSave]);

    const handleRemovePress = useCallback(() => {
        onRemove(file);
    }, [file, onRemove]);

    return (
        <div className={"flex items-center justify-end gap-1"}>
            <Button
                variant={"secondary"}
                size={"sm"}
                isDisabled={actionDisabled}
                onPress={handleActionPress}
            >
                {actionLabel}
            </Button>
            <Button
                variant={"secondary"}
                size={"icon-sm"}
                isDisabled={isBusy}
                aria-label={`Remove ${file.name}`}
                onPress={handleRemovePress}
            >
                {cancelIcon}
            </Button>
        </div>
    );
});

export function FileListTable({files, onRemove, onBusyChange}: FileListTableProps) {
    const [rows, setRows] = useState<Record<string, RowConversion>>({});
    const [conversionCount, setConversionCount] = useState(0);
    const [saveCount, setSaveCount] = useState(0);
    const isBusy = conversionCount > 0 || saveCount > 0;

    const rowsRef = useRef(rows);
    rowsRef.current = rows;
    const isBusyRef = useRef(isBusy);
    isBusyRef.current = isBusy;
    const filesRef = useRef(files);
    filesRef.current = files;

    const totalSize = useMemo(
        () => files.reduce((total, file) => total + file.size, 0),
        [files],
    );

    useEffect(() => {
        onBusyChange?.(isBusy);
    }, [isBusy, onBusyChange]);

    useEffect(() => {
        return () => onBusyChange?.(false);
    }, [onBusyChange]);

    const updateRow = useCallback((fileId: string, patch: Partial<RowConversion>) => {
        setRows((previousRows) => ({
            ...previousRows,
            [fileId]: {
                ...emptyRow,
                ...previousRows[fileId],
                ...patch,
            },
        }));
    }, []);

    const changeTarget = useCallback((fileId: string, target: string | null) => {
        const outputIds = rowsRef.current[fileId]?.outputIds ?? [];

        for (const outputId of outputIds) {
            void invoke("discard_converted_file", {id: outputId}).catch(ignoreError);
        }

        updateRow(fileId, {
            target,
            status: "idle",
            progress: 0,
            outputIds: [],
            outputNames: [],
            saving: false,
            savedPaths: [],
            error: null,
        });
    }, [updateRow]);

    const selectPdfPages = useCallback(async (file: File, fileId: string) => {
        if (isBusyRef.current) return;

        if (!isTauri()) {
            updateRow(fileId, {
                error: "Page selection is only available in the desktop app.",
            });
            return;
        }

        const current = rowsRef.current[fileId] ?? emptyRow;
        let preparedToken: string | null = null;

        setConversionCount((count) => count + 1);
        updateRow(fileId, {error: null});

        try {
            const [data, {openPdfPagePicker}] = await Promise.all([
                readFileAsBase64(file, ignoreError),
                import("@/components/ui/windows/pdf-page-picker-window"),
            ]);
            const prepared = await invoke<PdfDocumentInfo>("prepare_pdf", {
                fileName: file.name,
                data,
            });
            preparedToken = prepared.token;

            const pages = await openPdfPagePicker({
                ...prepared,
                target: current.target ?? "PNG",
            });

            if (!pages || pages.length === 0) {
                void invoke("discard_pdf", {token: preparedToken}).catch(ignoreError);
                return;
            }

            const latestRow = rowsRef.current[fileId] ?? emptyRow;

            if (latestRow.pdfToken) {
                void invoke("discard_pdf", {token: latestRow.pdfToken}).catch(ignoreError);
            }

            for (const outputId of latestRow.outputIds) {
                void invoke("discard_converted_file", {id: outputId}).catch(ignoreError);
            }

            updateRow(fileId, {
                status: "idle",
                progress: 0,
                pdfToken: preparedToken,
                selectedPages: pages,
                outputIds: [],
                outputNames: [],
                saving: false,
                savedPaths: [],
                error: null,
            });
            preparedToken = null;
        } catch (error) {
            if (preparedToken) {
                void invoke("discard_pdf", {token: preparedToken}).catch(ignoreError);
            }
            updateRow(fileId, {
                error: getErrorMessage(error, "Could not select PDF pages."),
            });
        } finally {
            setConversionCount((count) => Math.max(0, count - 1));
        }
    }, [updateRow]);

    const handleSelectPdfPages = useCallback((file: File, fileId: string) => {
        void selectPdfPages(file, fileId);
    }, [selectPdfPages]);

    const convertOne = useCallback(async (file: File, fileId: string, target: string) => {
        if (!isTauri()) {
            updateRow(fileId, {
                status: "error",
                progress: 0,
                error: "Conversion is only available in the desktop app.",
            });
            return;
        }

        let progressTimer: number | undefined;
        const current = rowsRef.current[fileId] ?? emptyRow;

        updateRow(fileId, {
            status: "converting",
            progress: 1,
            outputIds: [],
            outputNames: [],
            savedPaths: [],
            error: null,
        });

        try {
            if (isPdfFile(file)) {
                if (isPdfDocumentTarget(target)) {
                    updateRow(fileId, {progress: 25});
                    const outputId = createId();
                    const data = current.pdfToken
                        ? null
                        : await readFileAsBase64(file, (percent) => {
                            updateRow(fileId, {progress: Math.max(1, Math.round(percent * 0.4))});
                        });
                    updateRow(fileId, {progress: 65});

                    const result = await invoke<ConvertedFile>("convert_pdf_to_document", {
                        id: outputId,
                        fileName: file.name,
                        targetFormat: target,
                        data,
                        token: current.pdfToken,
                        pages: current.selectedPages.length > 0 ? current.selectedPages : null,
                    });

                    updateRow(fileId, {
                        status: "converted",
                        progress: 100,
                        outputIds: [result.id],
                        outputNames: [result.fileName],
                        savedPaths: [],
                        error: null,
                    });
                    return;
                }

                if (!current.pdfToken || current.selectedPages.length === 0) {
                    throw new Error("Select the PDF pages before converting.");
                }

                updateRow(fileId, {progress: 70});

                const ids = current.selectedPages.map(() => createId());
                const results = await invoke<ConvertedFile[]>("convert_pdf", {
                    token: current.pdfToken,
                    targetFormat: target,
                    pages: current.selectedPages,
                    ids,
                });

                updateRow(fileId, {
                    status: "converted",
                    progress: 100,
                    outputIds: results.map((result) => result.id),
                    outputNames: results.map((result) => result.fileName),
                    savedPaths: [],
                    error: null,
                });
                return;
            }

            let lastReadProgress = 0;
            const data = await readFileAsBase64(file, (percent) => {
                const nextProgress = Math.max(1, Math.round(percent * 0.35));
                if (nextProgress === lastReadProgress) return;
                lastReadProgress = nextProgress;
                updateRow(fileId, {progress: nextProgress});
            });

            updateRow(fileId, {progress: 40});

            progressTimer = window.setInterval(() => {
                setRows((previousRows) => {
                    const row = previousRows[fileId];

                    if (!row || row.status !== "converting" || row.progress >= 90) {
                        return previousRows;
                    }

                    return {
                        ...previousRows,
                        [fileId]: {...row, progress: Math.min(90, row.progress + 3)},
                    };
                });
            }, 300);

            const command = isAudioFile(file)
                ? "convert_audio"
                : isDocumentFile(file)
                    ? "convert_document"
                    : "convert_image";
            const outputId = createId();
            const result = await invoke<ConvertedFile>(command, {
                id: outputId,
                fileName: file.name,
                targetFormat: target,
                data,
            });

            updateRow(fileId, {
                status: "converted",
                progress: 100,
                outputIds: [result.id],
                outputNames: [result.fileName],
                savedPaths: [],
                error: null,
            });
        } catch (error) {
            updateRow(fileId, {
                status: "error",
                progress: 0,
                error: getErrorMessage(error, "Could not convert the file."),
            });
        } finally {
            if (progressTimer !== undefined) {
                window.clearInterval(progressTimer);
            }
        }
    }, [updateRow]);

    const convertRow = useCallback(async (file: File) => {
        if (isBusyRef.current) return;

        const fileId = getFileId(file);
        const target = rowsRef.current[fileId]?.target;

        if (!target || !isSupportedFile(file)) return;

        setConversionCount((count) => count + 1);

        try {
            await convertOne(file, fileId, target);
        } finally {
            setConversionCount((count) => Math.max(0, count - 1));
        }
    }, [convertOne]);

    const handleConvertRow = useCallback((file: File) => {
        void convertRow(file);
    }, [convertRow]);

    const convertAll = useCallback(async () => {
        if (isBusyRef.current) return;

        const currentRows = rowsRef.current;
        const pendingRows = filesRef.current.flatMap((file) => {
            const fileId = getFileId(file);
            const row = currentRows[fileId];

            if (!row?.target || row.status === "converted" || !isSupportedFile(file)) {
                return [];
            }

            return [{file, fileId, target: row.target}];
        });

        if (pendingRows.length === 0) return;

        setConversionCount((count) => count + 1);

        try {
            for (const pendingRow of pendingRows) {
                await convertOne(pendingRow.file, pendingRow.fileId, pendingRow.target);
            }
        } finally {
            setConversionCount((count) => Math.max(0, count - 1));
        }
    }, [convertOne]);

    const markSaving = useCallback((outputIds: string[], saving: boolean, error?: string) => {
        const idSet = new Set(outputIds);

        setRows((previousRows) => {
            const nextRows = {...previousRows};

            for (const [fileId, row] of Object.entries(nextRows)) {
                if (row.outputIds.some((outputId) => idSet.has(outputId))) {
                    nextRows[fileId] = {
                        ...row,
                        saving,
                        error: error ?? row.error,
                    };
                }
            }

            return nextRows;
        });
    }, []);

    const saveFiles = useCallback(async (outputIds: string[]) => {
        if (isBusyRef.current || outputIds.length === 0) return;

        setSaveCount((count) => count + 1);
        markSaving(outputIds, true);

        try {
            const savedPaths = await invoke<string[] | null>("save_converted_files", {ids: outputIds});

            if (!savedPaths) {
                markSaving(outputIds, false);
                return;
            }

            const savedById = new Map(outputIds.map((id, index) => [id, savedPaths[index] ?? null]));

            setRows((previousRows) => {
                const nextRows = {...previousRows};

                for (const [fileId, row] of Object.entries(nextRows)) {
                    const paths = row.outputIds
                        .map((outputId) => savedById.get(outputId))
                        .filter((path): path is string => Boolean(path));

                    if (paths.length > 0) {
                        nextRows[fileId] = {
                            ...row,
                            saving: false,
                            savedPaths: paths,
                            error: null,
                        };
                    }
                }

                return nextRows;
            });
        } catch (error) {
            markSaving(outputIds, false, getErrorMessage(error, "Could not save the converted files."));
        } finally {
            setSaveCount((count) => Math.max(0, count - 1));
        }
    }, [markSaving]);

    const saveRow = useCallback((fileId: string) => {
        const outputIds = rowsRef.current[fileId]?.outputIds ?? [];

        if (outputIds.length > 0) {
            void saveFiles(outputIds);
        }
    }, [saveFiles]);

    const handleRemove = useCallback((file: File) => {
        if (isBusyRef.current) return;

        const fileId = getFileId(file);
        const row = rowsRef.current[fileId] ?? emptyRow;

        if (row.pdfToken) {
            void invoke("discard_pdf", {token: row.pdfToken}).catch(ignoreError);
        }

        for (const outputId of row.outputIds) {
            void invoke("discard_converted_file", {id: outputId}).catch(ignoreError);
        }

        setRows((previousRows) => {
            const nextRows = {...previousRows};
            delete nextRows[fileId];
            return nextRows;
        });

        onRemove?.(file);
    }, [onRemove]);

    const convertedOutputIds: string[] = [];
    let hasPendingConversions = false;

    for (const file of files) {
        const row = rows[getFileId(file)];
        if (row) {
            if (row.outputIds.length > 0) {
                convertedOutputIds.push(...row.outputIds);
            }
            if (!hasPendingConversions && row.target && row.status !== "converted" && isSupportedFile(file)) {
                hasPendingConversions = true;
            }
        }
    }

    const footerLabel = conversionCount > 0
        ? "Converting…"
        : saveCount > 0
            ? "Saving…"
            : hasPendingConversions
                ? "Convert all"
                : "Save all";

    const footerDisabled = isBusy || (hasPendingConversions ? false : convertedOutputIds.length === 0);

    const handleFooterPress = () => {
        if (hasPendingConversions) {
            void convertAll();
        } else {
            void saveFiles(convertedOutputIds);
        }
    };

    return (
        <Table aria-label="Uploaded files">
            {tableHeader}
            <TableBody>
                {files.map((file) => {
                    const fileId = getFileId(file);
                    const row = rows[fileId] ?? emptyRow;
                    const isCompleted = row.status === "converted" && row.progress === 100;

                    return (
                        <TableRow key={fileId}>
                            <TableCell className="font-medium flex gap-2 items-center">
                                <FileNameCellContent
                                    file={file}
                                    isCompleted={isCompleted}
                                    progress={row.progress}
                                    error={row.error}
                                />
                            </TableCell>
                            <TableCell>
                                <ConvertCell
                                    file={file}
                                    fileId={fileId}
                                    target={row.target}
                                    disabled={isBusy}
                                    selectedPageCount={row.selectedPages.length}
                                    onTargetChange={changeTarget}
                                    onSelectPages={handleSelectPdfPages}
                                />
                            </TableCell>
                            <TableCell className="text-right">
                                <FileSizeText size={file.size}/>
                            </TableCell>
                            <TableCell className={"text-right"}>
                                <ActionsCellContent
                                    file={file}
                                    fileId={fileId}
                                    status={row.status}
                                    saving={row.saving}
                                    hasTarget={Boolean(row.target)}
                                    hasOutputs={row.outputIds.length > 0}
                                    isBusy={isBusy}
                                    onConvert={handleConvertRow}
                                    onSave={saveRow}
                                    onRemove={handleRemove}
                                />
                            </TableCell>
                        </TableRow>
                    );
                })}

            </TableBody>
            <TableFooter>
                <TableRow>
                    <TableCell>Total</TableCell>
                    <TableCell/>
                    <TableCell className="text-right">{formatFileSize(totalSize)}</TableCell>
                    <TableCell className={"text-right"}>
                        <Button size={"sm"} isDisabled={footerDisabled} onPress={handleFooterPress}>
                            {footerLabel}
                        </Button>
                    </TableCell>
                </TableRow>
            </TableFooter>
        </Table>
    );
}
