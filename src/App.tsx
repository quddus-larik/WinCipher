import {lazy, Suspense, useEffect, useState} from "react";
import type {MouseEvent} from "react";
import "./App.css";
import {Button} from "@/components/ui/button.tsx";
import {PlusIcon, Settings03Icon} from "@hugeicons/core-free-icons";
import {HugeiconsIcon} from '@hugeicons/react';
import {Tabs, TabsList, TabsTrigger} from "@/components/ui/tabs";
import {UploadPrompt} from "@/components/upload-prompt";
import {TitleBar} from "@/components/title-bar";
import {useFileUpload} from "@/hooks/use-file-upload";

const isPdfPagePicker = new URLSearchParams(window.location.search).get("window") === "pdf-page-picker";

const loadFileListTable = () => import("@/components/file-list-table");
const FileListTable = lazy(() =>
    loadFileListTable().then((mod) => ({default: mod.FileListTable})),
);
const PdfPagePicker = lazy(() =>
    import("@/components/ui/windows/pdf-page-picker").then((mod) => ({default: mod.PdfPagePicker})),
);

const acceptedFileTypes = "image/*,audio/*,video/mp4,video/quicktime,video/x-matroska,.png,.jpg,.jpeg,.jfif,.webp,.bmp,.gif,.tif,.tiff,.ico,.tga,.pnm,.ppm,.pgm,.pbm,.pam,.qoi,.hdr,.ff,.mp1,.mp2,.mp3,.wav,.wave,.flac,.aac,.m4a,.m4b,.mp4a,.ogg,.oga,.aiff,.aif,.aifc,.caf,.mka,.mp4,.m4v,.mov,.mkv,.doc,.docx,.txt,.md,.markdown,.html,.htm,.pdf,application/msword,application/vnd.openxmlformats-officedocument.wordprocessingml.document,text/plain,text/markdown,text/html,application/pdf";
const mainWithFilesClassName = "flex min-h-0 flex-1 flex-col gap-3 items-center w-full overflow-y-auto justify-start";
const mainEmptyClassName = "flex min-h-0 flex-1 flex-col gap-3 items-center w-full overflow-y-auto justify-center";

const tabsList = (
    <TabsList>
        <TabsTrigger id="convert">Convert</TabsTrigger>
        <TabsTrigger id="optimise" isDisabled={true}>Optimize</TabsTrigger>
    </TabsList>
);
const settingsIcon = <HugeiconsIcon icon={Settings03Icon}/>;
const plusIcon = <HugeiconsIcon icon={PlusIcon}/>;

function preventContextMenu(event: MouseEvent<HTMLDivElement>) {
    event.preventDefault();
}

function preloadFileListTable() {
    void loadFileListTable();
}

function MainApp() {
    const [isWorking, setIsWorking] = useState(false);
    const {
        files,
        isDraggingFile,
        fileInputRef,
        openFilePicker,
        removeFile,
        handleFileInputChange,
        dragHandlers,
    } = useFileUpload(isWorking);

    useEffect(() => {
        if (typeof window.requestIdleCallback === "function") {
            const idleId = window.requestIdleCallback(preloadFileListTable);
            return () => window.cancelIdleCallback(idleId);
        }

        const timeoutId = window.setTimeout(preloadFileListTable, 200);
        return () => window.clearTimeout(timeoutId);
    }, []);

    return (
        <div className={"flex h-svh w-full flex-col overflow-hidden bg-background"} onContextMenu={preventContextMenu}>
            <TitleBar/>
            <main
                className={files.length > 0 ? mainWithFilesClassName : mainEmptyClassName}
                onDragEnterCapture={preloadFileListTable}
                {...dragHandlers}
            >
                {files.length > 0 ? (
                    <Suspense fallback={null}>
                        <FileListTable
                            files={files}
                            onRemove={removeFile}
                            onBusyChange={setIsWorking}
                        />
                    </Suspense>
                ) : (
                    <UploadPrompt isDraggingFile={isDraggingFile}/>
                )}
                <input ref={fileInputRef} type="file"
                       accept={acceptedFileTypes}
                       multiple disabled={isWorking}
                       className={"hidden"} onChange={handleFileInputChange}/>


                <Tabs defaultSelectedKey="convert" isDisabled={isWorking}
                      className={"absolute bottom-3 left-1/2 -translate-x-1/2"}>
                    {tabsList}
                </Tabs>
                <Button className={"absolute bottom-3 left-3"} variant={"secondary"} size={"icon"}
                        isDisabled={true}>{settingsIcon}</Button>
                <Button className={"absolute bottom-3 right-3"} variant={"secondary"} size={"icon"}
                        isDisabled={isWorking} onHoverStart={preloadFileListTable} onFocus={preloadFileListTable}
                        onClick={openFilePicker}>{plusIcon}</Button>
            </main>
        </div>
    );
}

function App() {
    return isPdfPagePicker ? (
        <Suspense fallback={null}>
            <PdfPagePicker/>
        </Suspense>
    ) : (
        <MainApp/>
    );
}

export default App;
