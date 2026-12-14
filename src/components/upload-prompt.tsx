import {memo} from "react";
import {FileAddIcon, FileAttachmentIcon} from "@hugeicons/core-free-icons";
import {HugeiconsIcon} from "@hugeicons/react";

type UploadPromptProps = {
    isDraggingFile: boolean;
};

const dragIcon = <HugeiconsIcon icon={FileAddIcon} className={"size-20"}/>;
const idleIcon = <HugeiconsIcon icon={FileAttachmentIcon} className={"size-20"}/>;
const dragLabel = <p className={"text-sm text-muted-foreground"}>Drop it here</p>;
const idleLabel = <p className={"text-sm text-muted-foreground"}>Drag & Drop your files</p>;

export const UploadPrompt = memo(function UploadPrompt({isDraggingFile}: UploadPromptProps) {
    return (
        <>
            {isDraggingFile ? dragIcon : idleIcon}
            {isDraggingFile ? dragLabel : idleLabel}
        </>
    );
});
