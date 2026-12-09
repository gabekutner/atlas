import {useState} from "react";
import type {ChangeEvent, SubmitEvent} from "react";
import {Button} from "@components/ui/button";
import {Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle} from "@components/ui/dialog";
import {Input} from "@components/ui/input";

type NewProjectDialogProps = {
    /** Whether the dialog is showing */
    isOpen: boolean;

    /** Why the project wasn't created, when it wasn't */
    error: string;

    /** Called with the name the new project was given */
    onCreate: (name: string) => void;

    /** Called when the dialog is dismissed */
    onClose: () => void;
};

function NewProjectDialog({isOpen, error, onCreate, onClose}: NewProjectDialogProps) {
    const [name, setName] = useState("");

    const setNameChanged = (event: ChangeEvent<HTMLInputElement>) => {
        setName(event.target.value);
    };

    const setSubmitted = (event: SubmitEvent) => {
        event.preventDefault();
        onCreate(name);
    };

    const setOpenChanged = (isNowOpen: boolean) => {
        if (isNowOpen) {
            return;
        }

        onClose();
    };

    return (
        <Dialog open={isOpen} onOpenChange={setOpenChanged}>
            <DialogContent showCloseButton={false} className="sm:max-w-md">
                <form onSubmit={setSubmitted} className="grid gap-4">
                    <DialogHeader>
                        <DialogTitle className="text-white">New project</DialogTitle>
                    </DialogHeader>
                    <Input autoFocus placeholder="Name" aria-label="Name" autoComplete="off" value={name} onChange={setNameChanged} />
                    {!!error && <p className="text-[13px] text-delete">{error}</p>}
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>Cancel</Button>
                        <Button type="submit" disabled={!name.trim()}>Create project</Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

NewProjectDialog.displayName = "NewProjectDialog";

export default NewProjectDialog;
