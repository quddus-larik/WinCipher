import {listen} from "@tauri-apps/api/event";
import {WebviewWindow} from "@tauri-apps/api/webviewWindow";

export const PDF_PAGE_SELECTION_EVENT = "pdf-page-selection";

export type PdfDocumentInfo = {
    token: string;
    fileName: string;
    pageCount: number;
};

export type PdfPagePreview = {
    pageNumber: number;
    data: string;
};

export type PdfPageSelection = {
    token: string;
    pages: number[];
};

type OpenPdfPagePickerOptions = PdfDocumentInfo & {
    target: string;
};

export function openPdfPagePicker(options: OpenPdfPagePickerOptions): Promise<number[] | null> {
    return new Promise<number[] | null>((resolve, reject) => {
        let settled = false;
        let unlistenSelection: (() => void) | undefined;

        const finish = (pages: number[] | null, error?: unknown) => {
            if (settled) return;
            settled = true;
            unlistenSelection?.();

            if (error !== undefined) {
                reject(error);
                return;
            }

            resolve(pages);
        };

        listen<PdfPageSelection>(PDF_PAGE_SELECTION_EVENT, (event) => {
            if (event.payload?.token === options.token) {
                finish(event.payload.pages);
            }
        }).then((unlisten) => {
            unlistenSelection = unlisten;

            if (settled) {
                unlisten();
                return;
            }

            const query = new URLSearchParams({
                window: "pdf-page-picker",
                token: options.token,
                fileName: options.fileName,
                pageCount: String(options.pageCount),
                target: options.target,
            });

            try {
                const webview = new WebviewWindow(`pdf-page-picker-${options.token}`, {
                    url: `/?${query.toString()}`,
                    title: "Select PDF pages",
                    width: 760,
                    height: 620,
                    minWidth: 520,
                    minHeight: 420,
                    center: true,
                    resizable: true,
                    decorations: true,
                    parent: "main",
                });

                webview.once("tauri://destroyed", () => finish(null));
                webview.once("tauri://error", (event) => {
                    finish(null, new Error(String(event.payload ?? "Could not open the PDF page picker.")));
                });
            } catch (error) {
                finish(null, error);
            }
        }).catch((error) => finish(null, error));
    });
}
