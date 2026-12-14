import {memo, useCallback, useEffect, useMemo, useRef, useState} from "react";
import type {DragEvent, MouseEvent} from "react";
import {invoke} from "@tauri-apps/api/core";
import {emitTo} from "@tauri-apps/api/event";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {Button} from "@/components/ui/button";
import {Checkbox} from "@/components/ui/checkbox";
import {
    PDF_PAGE_SELECTION_EVENT,
    type PdfPagePreview,
} from "@/components/ui/windows/pdf-page-picker-window";
import {Badge} from "@/components/ui/badge.tsx";
import {ArrowRight02Icon} from "@hugeicons/core-free-icons";
import {HugeiconsIcon} from '@hugeicons/react';
import {Field} from "@/components/ui/field.tsx";
import {Label} from "@/components/ui/label.tsx";
import {Separator} from "@/components/ui/separator.tsx";

const headerTitle = <h1 className={"text-lg font-semibold"}>Select pages</h1>;
const headerSubtitle = <p className={"text-sm"}>Select PDF pages to export as image.</p>;
const pdfBadge = <Badge variant={"secondary"}>PDF</Badge>;
const arrowIcon = <HugeiconsIcon icon={ArrowRight02Icon} size={20}/>;
const selectAllLabel = <Label htmlFor={"select-pages"}>Select all</Label>;
const separator = <Separator/>;
const loadingView = (
    <div className={"flex min-h-0 flex-1 items-center justify-center text-sm text-muted-foreground"}>
        Rendering page previews…
    </div>
);

function preventContextMenu(event: MouseEvent<HTMLDivElement>) {
    event.preventDefault();
}

function preventDragStart(event: DragEvent<HTMLImageElement>) {
    event.preventDefault();
}

function stopPropagation(event: MouseEvent<HTMLSpanElement>) {
    event.stopPropagation();
}

function closeWindow() {
    return getCurrentWindow().close();
}

function handleCancelPress() {
    void closeWindow();
}

function getErrorMessage(error: unknown, fallback: string) {
    if (typeof error === "string") return error;
    if (error instanceof Error) return error.message;
    return fallback;
}

const PdfPageCard = memo(function PdfPageCard({
                                                  pageNumber,
                                                  data,
                                                  isSelected,
                                                  onToggle,
                                              }: {
    pageNumber: number;
    data: string;
    isSelected: boolean;
    onToggle: (pageNumber: number) => void;
}) {
    const handleToggle = useCallback(() => {
        onToggle(pageNumber);
    }, [onToggle, pageNumber]);

    return (
        <div
            onClick={handleToggle}
            className={`flex cursor-pointer flex-col gap-2 rounded-md border p-2 transition-colors [content-visibility:auto] [contain-intrinsic-size:auto_196px] ${isSelected
                ? "border-primary bg-primary/5"
                : "border-border hover:bg-accent/40"}`}
        >
            <img
                src={`data:image/jpeg;base64,${data}`}
                alt={`Preview of page ${pageNumber}`}
                className={"h-36 w-full rounded-sm bg-white object-contain select-none"}
                draggable={false}
                onDragStart={preventDragStart}
            />
            <div className={"flex items-center gap-2"}>
                <span onClick={stopPropagation}>
                    <Checkbox
                        isSelected={isSelected}
                        onChange={handleToggle}
                        aria-label={`Select page ${pageNumber}`}
                    />
                </span>
                <span className={"text-sm"}>Page {pageNumber}</span>
            </div>
        </div>
    );
});

export function PdfPagePicker() {
    const params = useMemo(() => new URLSearchParams(window.location.search), []);
    const token = params.get("token") ?? "";
    const target = params.get("target") ?? "PNG";
    const isContextMenu = params.get("mode") === "context-menu";

    const [previews, setPreviews] = useState<PdfPagePreview[]>([]);
    const [selectedPages, setSelectedPages] = useState<Set<number>>(() => new Set());
    const [isLoading, setIsLoading] = useState(true);
    const [isExporting, setIsExporting] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const didLoad = useRef(false);
    const selectedPagesRef = useRef(selectedPages);
    selectedPagesRef.current = selectedPages;
    const isExportingRef = useRef(isExporting);
    isExportingRef.current = isExporting;

    useEffect(() => {
        if (didLoad.current) return;
        didLoad.current = true;

        if (!token) {
            setError("This page picker was opened without a PDF token.");
            setIsLoading(false);
            return;
        }

        invoke<PdfPagePreview[]>("get_pdf_page_previews", {token})
            .then((result) => {
                setPreviews(result);
                setSelectedPages(new Set(result.map((preview) => preview.pageNumber)));
            })
            .catch((reason) => {
                setError(getErrorMessage(reason, "Could not load PDF pages."));
            })
            .finally(() => setIsLoading(false));
    }, [token]);

    const allPageNumbers = useMemo(
        () => previews.map((preview) => preview.pageNumber),
        [previews],
    );
    const allSelected = previews.length > 0 && selectedPages.size === previews.length;
    const someSelected = selectedPages.size > 0 && !allSelected;

    const togglePage = useCallback((pageNumber: number) => {
        setSelectedPages((previous) => {
            const next = new Set(previous);

            if (next.has(pageNumber)) {
                next.delete(pageNumber);
            } else {
                next.add(pageNumber);
            }

            return next;
        });
    }, []);

    const handleSelectAllChange = useCallback((isSelected: boolean) => {
        setSelectedPages(isSelected ? new Set(allPageNumbers) : new Set());
    }, [allPageNumbers]);

    const handleExport = useCallback(async () => {
        const currentSelected = selectedPagesRef.current;
        if (currentSelected.size === 0 || isExportingRef.current) return;

        isExportingRef.current = true;
        setIsExporting(true);

        try {
            const pages = Array.from(currentSelected).sort((a, b) => a - b);

            if (isContextMenu) {
                await invoke("export_context_pdf_pages", {
                    token,
                    targetFormat: target,
                    pages,
                });
            } else {
                await emitTo("main", PDF_PAGE_SELECTION_EVENT, {
                    token,
                    pages,
                });
            }

            await closeWindow();
        } catch (reason) {
            setError(getErrorMessage(reason, "Could not send the selected pages."));
            isExportingRef.current = false;
            setIsExporting(false);
        }
    }, [isContextMenu, target, token]);

    const handleExportPress = useCallback(() => {
        void handleExport();
    }, [handleExport]);

    return (
        <div
            className={"flex h-svh w-full flex-col gap-4 bg-background p-5 text-foreground"}
            onContextMenu={preventContextMenu}
        >
            <div className={"flex flex-col"}>
                <div className={"flex justify-between items-center"}>
                    {headerTitle}
                    <div className={"flex gap-1 items-center mt-2"}>
                        {pdfBadge}
                        {arrowIcon}
                        <Badge variant={"secondary"}>{target}</Badge>
                    </div>
                </div>
                {headerSubtitle}
            </div>

            <div className={"flex items-center justify-between w-full"}>
                <Field orientation={"horizontal"}>
                    <Checkbox
                        name={"select-pages"}
                        id={"select-pages"}
                        isSelected={allSelected}
                        isIndeterminate={someSelected}
                        isDisabled={isLoading || previews.length === 0}
                        onChange={handleSelectAllChange}
                    />
                    {selectAllLabel}
                </Field>
                <span className={"text-xs text-muted-foreground shrink-0"}>
                    {selectedPages.size} of {previews.length} selected
                </span>
            </div>
            {separator}

            {error ? (
                <div
                    className={"rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive"}>
                    {error}
                </div>
            ) : null}

            {isLoading ? (
                loadingView
            ) : (
                <div
                    className={"grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(140px,1fr))] content-start gap-3 overflow-y-auto"}>
                    {previews.map((preview) => (
                        <PdfPageCard
                            key={preview.pageNumber}
                            pageNumber={preview.pageNumber}
                            data={preview.data}
                            isSelected={selectedPages.has(preview.pageNumber)}
                            onToggle={togglePage}
                        />
                    ))}
                </div>
            )}

            <div className={"flex items-center justify-end gap-2 border-t border-border pt-3"}>
                <Button variant={"secondary"} isDisabled={isExporting} onPress={handleCancelPress}>
                    Cancel
                </Button>
                <Button
                    isDisabled={isLoading || selectedPages.size === 0 || isExporting}
                    onPress={handleExportPress}
                >
                    {isExporting ? "Exporting…" : `Export ${selectedPages.size} page${selectedPages.size === 1 ? "" : "s"}`}
                </Button>
            </div>
        </div>
    );
}
