import {useEffect, useMemo, useRef, useState} from "react";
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

function getErrorMessage(error: unknown, fallback: string) {
    if (typeof error === "string") return error;
    if (error instanceof Error) return error.message;
    return fallback;
}

export function PdfPagePicker() {
    const params = useMemo(() => new URLSearchParams(window.location.search), []);
    const token = params.get("token") ?? "";
    // const fileName = params.get("fileName") ?? "document.pdf";
    const target = params.get("target") ?? "PNG";

    const [previews, setPreviews] = useState<PdfPagePreview[]>([]);
    const [selectedPages, setSelectedPages] = useState<Set<number>>(() => new Set());
    const [isLoading, setIsLoading] = useState(true);
    const [isExporting, setIsExporting] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const didLoad = useRef(false);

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

    const allSelected = previews.length > 0 && selectedPages.size === previews.length;
    const someSelected = selectedPages.size > 0 && !allSelected;

    const togglePage = (pageNumber: number) => {
        setSelectedPages((previous) => {
            const next = new Set(previous);

            if (next.has(pageNumber)) {
                next.delete(pageNumber);
            } else {
                next.add(pageNumber);
            }

            return next;
        });
    };

    const closeWindow = async () => {
        await getCurrentWindow().close();
    };

    const handleExport = async () => {
        if (selectedPages.size === 0 || isExporting) return;
        setIsExporting(true);

        try {
            await emitTo("main", PDF_PAGE_SELECTION_EVENT, {
                token,
                pages: Array.from(selectedPages).sort((a, b) => a - b),
            });
            await closeWindow();
        } catch (reason) {
            setError(getErrorMessage(reason, "Could not send the selected pages."));
            setIsExporting(false);
        }
    };

    return (
        <div
            className={"flex h-svh w-full flex-col gap-4 bg-background p-5 text-foreground"}
            onContextMenu={(event) => event.preventDefault()}
        >
            <div className={"flex flex-col"}>
                <div className={"flex justify-between items-center"}>
                    <h1 className={"text-lg font-semibold"}>Select pages</h1>
                    <div className={"flex gap-1 items-center mt-2"}>
                        <Badge variant={"secondary"}>PDF</Badge>
                        <HugeiconsIcon icon={ArrowRight02Icon} size={20}/>
                        <Badge variant={"secondary"}>{target}</Badge>
                    </div>
                </div>
                <p className={"text-sm"}>Select PDF pages to export as image.</p>
                {/*<p className={"truncate text-sm text-muted-foreground"} title={fileName}>*/}
                {/*    {fileName} → {target}*/}
                {/*</p>*/}
            </div>

            <div className={"flex items-center justify-between w-full"}>
                <Field orientation={"horizontal"}>
                    <Checkbox
                        name={"select-pages"}
                        id={"select-pages"}
                        isSelected={allSelected}
                        isIndeterminate={someSelected}
                        isDisabled={isLoading || previews.length === 0}
                        onChange={(isSelected) => {
                            setSelectedPages(isSelected ? new Set(previews.map((preview) => preview.pageNumber)) : new Set());
                        }}
                    />
                    <Label htmlFor={"select-pages"}>Select all</Label>
                </Field>
                <span className={"text-xs text-muted-foreground shrink-0"}>
                    {selectedPages.size} of {previews.length} selected
                </span>
            </div>
            <Separator/>

            {error ? (
                <div
                    className={"rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive"}>
                    {error}
                </div>
            ) : null}

            {isLoading ? (
                <div className={"flex min-h-0 flex-1 items-center justify-center text-sm text-muted-foreground"}>
                    Rendering page previews…
                </div>
            ) : (
                <div
                    className={"grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(140px,1fr))] content-start gap-3 overflow-y-auto"}>
                    {previews.map((preview) => (
                        <div
                            key={preview.pageNumber}
                            onClick={() => togglePage(preview.pageNumber)}
                            className={`flex cursor-pointer flex-col gap-2 rounded-md border p-2 transition-colors ${selectedPages.has(preview.pageNumber)
                                ? "border-primary bg-primary/5"
                                : "border-border hover:bg-accent/40"}`}
                        >
                            <img
                                src={`data:image/jpeg;base64,${preview.data}`}
                                alt={`Preview of page ${preview.pageNumber}`}
                                className={"h-36 w-full rounded-sm bg-white object-contain select-none"}
                                draggable={false}
                                onDragStart={(event) => event.preventDefault()}
                            />
                            <div className={"flex items-center gap-2"}>
                                <span onClick={(event) => event.stopPropagation()}>
                                    <Checkbox
                                        isSelected={selectedPages.has(preview.pageNumber)}
                                        onChange={() => togglePage(preview.pageNumber)}
                                        aria-label={`Select page ${preview.pageNumber}`}
                                    />
                                </span>
                                <span className={"text-sm"}>Page {preview.pageNumber}</span>
                            </div>
                        </div>
                    ))}
                </div>
            )}

            <div className={"flex items-center justify-end gap-2 border-t border-border pt-3"}>
                <Button variant={"secondary"} isDisabled={isExporting} onPress={() => void closeWindow()}>
                    Cancel
                </Button>
                <Button
                    isDisabled={isLoading || selectedPages.size === 0 || isExporting}
                    onPress={() => void handleExport()}
                >
                    {isExporting ? "Exporting…" : `Export ${selectedPages.size} page${selectedPages.size === 1 ? "" : "s"}`}
                </Button>
            </div>
        </div>
    );
}
