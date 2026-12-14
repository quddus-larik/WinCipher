import {memo, useCallback, useEffect, useRef, useState} from "react";
import {
    AlertCircleIcon,
    Cancel01Icon,
    MinusSignIcon,
    RefreshIcon,
} from "@hugeicons/core-free-icons";
import {HugeiconsIcon} from "@hugeicons/react";
import {isTauri} from "@tauri-apps/api/core";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {relaunch} from "@tauri-apps/plugin-process";
import {check, type Update} from "@tauri-apps/plugin-updater";
import {Button} from "@/components/ui/button";
import {
    Dialog,
    DialogClose,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/components/ui/dialog";

type UpdateDialog = {
    title: string;
    message: string;
    detail: string;
};

const appTitle = <p className={"text-xs"}>WinCipher</p>;
const refreshIcon = <HugeiconsIcon icon={RefreshIcon} strokeWidth={2} className={"size-3.5"}/>;
const minimizeIcon = <HugeiconsIcon icon={MinusSignIcon}/>;
const closeIcon = <HugeiconsIcon icon={Cancel01Icon}/>;
const alertIcon = (
    <HugeiconsIcon
        icon={AlertCircleIcon}
        strokeWidth={2}
        className={"size-4 shrink-0"}
    />
);
const dialogFooter = (
    <DialogFooter>
        <DialogClose>Close</DialogClose>
    </DialogFooter>
);

function ignoreError() {
}

function getAppWindow() {
    return isTauri() ? getCurrentWindow() : null;
}

function minimizeAppWindow() {
    getAppWindow()?.minimize();
}

function closeAppWindow() {
    getAppWindow()?.close();
}

function getErrorMessage(error: unknown) {
    if (error instanceof Error && error.message.trim()) {
        return error.message;
    }

    if (typeof error === "string" && error.trim()) {
        return error;
    }

    return "An unknown error occurred. Please try again later.";
}

export const TitleBar = memo(function TitleBar() {
    const [update, setUpdate] = useState<Update | null>(null);
    const [isChecking, setIsChecking] = useState(false);
    const [isUpdating, setIsUpdating] = useState(false);
    const [dialog, setDialog] = useState<UpdateDialog | null>(null);

    const activeRef = useRef(true);
    const updateHandleRef = useRef<Update | null>(null);
    const isCheckingRef = useRef(false);
    const isUpdatingRef = useRef(false);

    const closeUpdateHandle = useCallback(() => {
        const handle = updateHandleRef.current;
        updateHandleRef.current = null;

        if (handle) {
            void handle.close().catch(ignoreError);
        }
    }, []);

    const showError = useCallback((title: string, message: string, error: unknown) => {
        setDialog({title, message, detail: getErrorMessage(error)});
    }, []);

    const runUpdateCheck = useCallback(async () => {
        if (isCheckingRef.current) return;

        isCheckingRef.current = true;
        setIsChecking(true);
        setDialog(null);
        setUpdate(null);
        closeUpdateHandle();

        try {
            const availableUpdate = await check();

            if (!activeRef.current) {
                if (availableUpdate) {
                    void availableUpdate.close().catch(ignoreError);
                }

                return;
            }

            updateHandleRef.current = availableUpdate;
            setUpdate(availableUpdate);
        } catch (error) {
            console.error("Could not check for WinCipher updates.", error);

            if (activeRef.current) {
                showError(
                    "Update check failed",
                    "WinCipher could not check for updates. Check your connection and try again.",
                    error
                );
            }
        } finally {
            isCheckingRef.current = false;
            if (activeRef.current) {
                setIsChecking(false);
            }
        }
    }, [closeUpdateHandle, showError]);

    useEffect(() => {
        activeRef.current = true;
        void runUpdateCheck();

        return () => {
            activeRef.current = false;
            closeUpdateHandle();
        };
    }, [runUpdateCheck, closeUpdateHandle]);

    const handleUpdate = useCallback(async () => {
        const currentUpdate = updateHandleRef.current;
        if (!currentUpdate || isUpdatingRef.current) return;

        isUpdatingRef.current = true;
        setIsUpdating(true);
        setDialog(null);

        try {
            await currentUpdate.downloadAndInstall();
            await relaunch();
        } catch (error) {
            console.error("Could not install the WinCipher update.", error);
            showError(
                "Update failed",
                `WinCipher could not update to version ${currentUpdate.version}. Check your connection and try again.`,
                error
            );
        } finally {
            isUpdatingRef.current = false;
            setIsUpdating(false);
        }
    }, [showError]);

    const handleCheckPress = useCallback(() => {
        void runUpdateCheck();
    }, [runUpdateCheck]);

    const handleUpdatePress = useCallback(() => {
        void handleUpdate();
    }, [handleUpdate]);

    const handleDialogOpenChange = useCallback((open: boolean) => {
        if (!open) setDialog(null);
    }, []);

    return (
        <>
            <header
                data-tauri-drag-region
                className={
                    "flex h-8 w-full shrink-0 select-none items-center justify-between gap-1 border-b border-border/60 bg-background px-1 pl-2"
                }
            >
                {appTitle}
                <div>
                    {update ? (
                        <Button
                            aria-label={`Update to version ${update.version}`}
                            size={"sm"}
                            isDisabled={isUpdating}
                            onPress={handleUpdatePress}
                        >
                            {isUpdating ? "Updating…" : "Update now"}
                        </Button>
                    ) : (
                        <Button
                            aria-label={"Check for updates"}
                            size={"sm"}
                            variant={"ghost"}
                            isDisabled={isChecking || isUpdating}
                            onPress={handleCheckPress}
                        >
                            {refreshIcon}
                            {isChecking ? "Checking…" : "Check for updates"}
                        </Button>
                    )}
                    <Button
                        aria-label={"Minimize"}
                        variant={"ghost"}
                        size={"icon-sm"}
                        onPress={minimizeAppWindow}
                    >
                        {minimizeIcon}
                    </Button>
                    <Button
                        aria-label={"Close"}
                        variant={"ghost"}
                        size={"icon-sm"}
                        className={"hover:bg-destructive/10 hover:text-destructive"}
                        onPress={closeAppWindow}
                    >
                        {closeIcon}
                    </Button>
                </div>
            </header>

            <Dialog
                isOpen={dialog !== null}
                onOpenChange={handleDialogOpenChange}
                isDismissable={false}
                showCloseButton={false}
            >
                <DialogHeader>
                    <div className={"flex items-center gap-2 text-destructive"}>
                        {alertIcon}
                        <DialogTitle>{dialog?.title}</DialogTitle>
                    </div>
                    <DialogDescription>{dialog?.message}</DialogDescription>
                    <DialogDescription className={"break-words text-foreground/80"}>
                        {dialog?.detail}
                    </DialogDescription>
                </DialogHeader>
                {dialogFooter}
            </Dialog>
        </>
    );
});
