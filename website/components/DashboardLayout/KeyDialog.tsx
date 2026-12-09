import {Button} from "@components/ui/button";
import {Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle} from "@components/ui/dialog";
import CredentialCard from "./CredentialCard";

type KeyDialogProps = {
    /** The API key the server just gave, which shows the dialog while it is set */
    apiKey: string;

    /** Called when the dialog is dismissed */
    onClose: () => void;
};

function KeyDialog({apiKey, onClose}: KeyDialogProps) {
    const setOpenChanged = (isNowOpen: boolean) => {
        if (isNowOpen) {
            return;
        }

        onClose();
    };

    return (
        <Dialog open={!!apiKey} onOpenChange={setOpenChanged}>
            <DialogContent showCloseButton={false} className="sm:max-w-xl">
                <DialogHeader>
                    <DialogTitle className="text-white">Copy the API key</DialogTitle>
                    <DialogDescription>The key isn&apos;t shown again.</DialogDescription>
                </DialogHeader>
                <CredentialCard title="API key" value={apiKey} canCopy />
                <DialogFooter>
                    <Button onClick={onClose}>Done</Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}

KeyDialog.displayName = "KeyDialog";

export default KeyDialog;
