import {useRouter} from "next/router";
import {useState} from "react";
import type {ReactNode, SubmitEvent} from "react";
import {FiLock, FiMail} from "react-icons/fi";
import CONST from "@website/CONST";
import post from "@website/libs/post";
import Button from "./Button";
import TextInput from "./TextInput";

type CredentialsFormProps = {
    /** The path on the server that takes the email and password */
    path: string;

    /** The text of the button that sends the form */
    submitLabel: string;

    /** What replaces the form once it is sent, when sending it doesn't sign in */
    sentMessage?: string;

    /** The content between the inputs and the button */
    children?: ReactNode;
};

function CredentialsForm({path, submitLabel, sentMessage, children}: CredentialsFormProps) {
    const router = useRouter();
    const [email, setEmail] = useState("");
    const [password, setPassword] = useState("");
    const [error, setError] = useState("");
    const [isSending, setIsSending] = useState(false);
    const [isSent, setIsSent] = useState(false);

    const setEntered = () => {
        if (sentMessage) {
            setIsSent(true);
            return;
        }

        router.push(CONST.ROUTES.DASHBOARD);
    };

    const setSent = () => {
        setError("");
        setIsSending(true);

        post(path, {email, password})
            .then(setEntered)
            .catch((failure) => setError(failure.message))
            .finally(() => setIsSending(false));
    };

    const setSubmitted = (event: SubmitEvent) => {
        event.preventDefault();
        setSent();
    };

    if (isSent) {
        return <p className="rounded-xl border border-line bg-soft px-4 py-3.5 text-sm text-text">{sentMessage}</p>;
    }

    return (
        <form onSubmit={setSubmitted}>
            <div className="flex flex-col gap-3">
                <TextInput type="email" placeholder="Email" icon={<FiMail />} value={email} onChangeText={setEmail} />
                <TextInput type="password" placeholder="Password" icon={<FiLock />} value={password} onChangeText={setPassword} />
            </div>
            {!!error && <p className="mt-3 text-[13px] text-delete">{error}</p>}
            {children}
            <input type="submit" hidden />
            <Button onPress={setSent} isSmall isWide isDisabled={isSending}>{submitLabel}</Button>
        </form>
    );
}

CredentialsForm.displayName = "CredentialsForm";

export default CredentialsForm;
