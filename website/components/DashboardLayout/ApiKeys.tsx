import {Eye, EyeOff, RefreshCw} from "lucide-react";
import {useState} from "react";
import CONST from "@website/CONST";
import request from "@website/libs/request";
import {Button} from "@components/ui/button";
import ConfirmDialog from "./ConfirmDialog";
import CredentialCard from "./CredentialCard";
import type {Project} from "./types";

type ApiKeysProps = {
    /** The project the credentials belong to */
    project: Project;

    /** Called when rolling the API key is confirmed */
    onRoll: () => void;
};

function ApiKeys({project, onRoll}: ApiKeysProps) {
    const [secret, setSecret] = useState("");
    const [isRolling, setIsRolling] = useState(false);

    const setSecretToggled = () => {
        if (secret) {
            setSecret("");
            return;
        }

        request<{secret: string}>("GET", `/api/projects/${project.id}/secret`)
            .then((revealed) => setSecret(revealed.secret));
    };

    const setRolling = () => {
        setIsRolling(true);
    };

    const setRollingClosed = () => {
        setIsRolling(false);
    };

    const setRollConfirmed = () => {
        setIsRolling(false);
        onRoll();
    };

    return (
        <>
            <CredentialCard title="Project ID" value={project.id} canCopy />
            <CredentialCard title="API key" description="Authenticates the HTTP requests your backend makes." value={`atlas_${CONST.HIDDEN_CREDENTIAL}`}>
                <Button variant="outline" onClick={setRolling}>
                    <RefreshCw />
                    Roll key
                </Button>
            </CredentialCard>
            <CredentialCard title="Secret key" description="Used with the project ID to create the JWTs you'll issue so your app can connect to the WebSocket." value={secret || CONST.HIDDEN_CREDENTIAL} canCopy={!!secret}>
                <Button variant="outline" onClick={setSecretToggled}>
                    {secret ? <EyeOff /> : <Eye />}
                    {secret ? "Hide" : "Show"}
                </Button>
            </CredentialCard>
            <ConfirmDialog isOpen={isRolling} title="Roll the API key?" description="The current key stops working." confirmLabel="Roll key" onConfirm={setRollConfirmed} onClose={setRollingClosed} />
        </>
    );
}

ApiKeys.displayName = "ApiKeys";

export default ApiKeys;
