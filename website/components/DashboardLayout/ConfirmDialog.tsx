import {Button} from "@components/ui/button";
import {Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle} from "@components/ui/dialog";

type ConfirmDialogProps = {
    /** Whether the dialog is showing */
    isOpen: boolean;

    /** The question the dialog asks */
    title: string;

    /** What confirming does */
    description: string;

    /** The text of the button that confirms */
    confirmLabel: string;

    /** Called when the button that confirms is pressed */
    onConfirm: () => void;

    /** Called when the dialog is dismissed */
    onClose: () => void;
};

function ConfirmDialog({isOpen, title, description, confirmLabel, onConfirm, onClose}: ConfirmDialogProps) {
    const setOpenChanged = (isNowOpen: boolean) => {
        if (isNowOpen) {
            return;
        }

        onClose();
    };

    return (
        <Dialog open={isOpen} onOpenChange={setOpenChanged}>
            <DialogContent showCloseButton={false} className="sm:max-w-md">
                <DialogHeader>
                    <DialogTitle className="text-white">{title}</DialogTitle>
                    <DialogDescription>{description}</DialogDescription>
                </DialogHeader>
                <DialogFooter>
                    <Button variant="outline" onClick={onClose}>Cancel</Button>
                    <Button variant="destructive" onClick={onConfirm}>{confirmLabel}</Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}

ConfirmDialog.displayName = "ConfirmDialog";

export default ConfirmDialog;
