import {useCallback, useMemo, useRef, useState} from "react";
import type {ChangeEvent, DragEvent} from "react";
import {isSupportedFile} from "@/lib/file-utils";

const isFileDrag = (event: DragEvent<HTMLElement>) =>
    event.dataTransfer.types.includes("Files");

export function useFileUpload(disabled = false) {
    const [isDraggingFile, setIsDraggingFile] = useState(false);
    const [files, setFiles] = useState<File[]>([]);
    const dragDepth = useRef(0);
    const fileInputRef = useRef<HTMLInputElement>(null);
    const disabledRef = useRef(disabled);
    disabledRef.current = disabled;

    const addFiles = useCallback((fileList: FileList | null) => {
        if (disabledRef.current || !fileList || fileList.length === 0) return;

        const acceptedFiles = Array.from(fileList).filter(isSupportedFile);
        if (acceptedFiles.length === 0) return;

        setFiles((previousFiles) => [...previousFiles, ...acceptedFiles]);
    }, []);

    const openFilePicker = useCallback(() => {
        if (disabledRef.current) return;
        fileInputRef.current?.click();
    }, []);

    const removeFile = useCallback((file: File) => {
        setFiles((previousFiles) => previousFiles.filter((current) => current !== file));
    }, []);

    const handleFileInputChange = useCallback((event: ChangeEvent<HTMLInputElement>) => {
        addFiles(event.target.files);
        event.target.value = "";
    }, [addFiles]);

    const handleDragEnter = useCallback((event: DragEvent<HTMLElement>) => {
        if (disabledRef.current || !isFileDrag(event)) return;
        event.preventDefault();
        dragDepth.current += 1;
        if (dragDepth.current === 1) {
            setIsDraggingFile(true);
        }
    }, []);

    const handleDragOver = useCallback((event: DragEvent<HTMLElement>) => {
        if (disabledRef.current || !isFileDrag(event)) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = "copy";
    }, []);

    const handleDragLeave = useCallback((event: DragEvent<HTMLElement>) => {
        if (!isFileDrag(event)) return;
        dragDepth.current = Math.max(0, dragDepth.current - 1);
        if (dragDepth.current === 0 || event.relatedTarget === null) {
            dragDepth.current = 0;
            setIsDraggingFile(false);
        }
    }, []);

    const handleDrop = useCallback((event: DragEvent<HTMLElement>) => {
        event.preventDefault();
        dragDepth.current = 0;
        setIsDraggingFile(false);
        addFiles(event.dataTransfer.files);
    }, [addFiles]);

    const dragHandlers = useMemo(() => ({
        onDragEnter: handleDragEnter,
        onDragOver: handleDragOver,
        onDragLeave: handleDragLeave,
        onDrop: handleDrop,
    }), [handleDragEnter, handleDragOver, handleDragLeave, handleDrop]);

    return {
        files,
        isDraggingFile,
        fileInputRef,
        openFilePicker,
        removeFile,
        handleFileInputChange,
        dragHandlers,
    };
}
