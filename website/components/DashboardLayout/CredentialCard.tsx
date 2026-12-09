import {Check, Copy} from "lucide-react";
import {useState} from "react";
import type {ReactNode} from "react";
import CONST from "@website/CONST";
import {Button} from "@components/ui/button";
import {Input} from "@components/ui/input";

type CredentialCardProps = {
    /** The name of the credential */
    title: string;

    /** What the credential is used for */
    description?: string;

    /** The credential, or dots standing in for it while it is hidden */
    value: string;

    /** Whether the value is the real credential and can be copied */
    canCopy?: boolean;

    /** The buttons after the value */
    children?: ReactNode;
};

function CredentialCard({title, description, value, canCopy = false, children}: CredentialCardProps) {
    const [isCopied, setIsCopied] = useState(false);

    const setCopied = () => {
        navigator.clipboard.writeText(value)
            .then(() => setIsCopied(true))
            .then(() => setTimeout(setIsCopied, CONST.CODE_COPIED_DURATION, false));
    };

    return (
        <section className="rounded-xl border bg-card p-5">
            <h2 className="text-sm font-medium text-white">{title}</h2>
            {!!description && <p className="mt-1 text-sm text-muted-foreground">{description}</p>}
            <div className="mt-3 flex gap-2">
                <Input readOnly value={value} aria-label={title} className="font-mono text-[13px]" />
                {canCopy && (
                    <Button variant="outline" onClick={setCopied}>
                        {isCopied ? <Check /> : <Copy />}
                        {isCopied ? "Copied" : "Copy"}
                    </Button>
                )}
                {children}
            </div>
        </section>
    );
}

CredentialCard.displayName = "CredentialCard";

export default CredentialCard;
