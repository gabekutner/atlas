import Link from "next/link";
import {useRouter} from "next/router";
import {useState} from "react";
import type {SubmitEvent} from "react";
import {FiLock} from "react-icons/fi";
import CONST from "@website/CONST";
import post from "@website/libs/post";
import AuthLayout from "@components/AuthLayout";
import Button from "@components/Button";
import TextInput from "@components/TextInput";

function ResetPassword() {
    const router = useRouter();
    const [password, setPassword] = useState("");
    const [error, setError] = useState("");
    const [isSending, setIsSending] = useState(false);

    const setSent = () => {
        setError("");
        setIsSending(true);

        post(`/api/password-resets/${encodeURIComponent(String(router.query.token))}`, {password})
            .then(() => router.push(CONST.ROUTES.DASHBOARD))
            .catch((failure) => setError(failure.message))
            .finally(() => setIsSending(false));
    };

    const setSubmitted = (event: SubmitEvent) => {
        event.preventDefault();
        setSent();
    };

    return (
        <AuthLayout title="Set a new password" description="Choose a password of at least 8 characters.">
            <form onSubmit={setSubmitted} className="mt-6">
                <TextInput type="password" placeholder="New password" icon={<FiLock />} value={password} onChangeText={setPassword} />
                {!!error && <p className="mt-3 text-[13px] text-delete">{error}</p>}
                <div className="mb-6" />
                <input type="submit" hidden />
                <Button onPress={setSent} isSmall isWide isDisabled={isSending}>Set password</Button>
            </form>
            <p className="mt-6 text-center text-[13px] text-text">
                <Link href={CONST.ROUTES.SIGN_IN} className="font-medium text-brand hover:text-ink">Back to sign in</Link>
            </p>
        </AuthLayout>
    );
}

ResetPassword.displayName = "ResetPassword";

export default ResetPassword;
