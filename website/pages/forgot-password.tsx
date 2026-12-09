import Link from "next/link";
import {useState} from "react";
import type {SubmitEvent} from "react";
import {FiMail} from "react-icons/fi";
import CONST from "@website/CONST";
import post from "@website/libs/post";
import AuthLayout from "@components/AuthLayout";
import Button from "@components/Button";
import TextInput from "@components/TextInput";

function ForgotPassword() {
    const [email, setEmail] = useState("");
    const [error, setError] = useState("");
    const [isSending, setIsSending] = useState(false);
    const [isSent, setIsSent] = useState(false);

    const setSent = () => {
        setError("");
        setIsSending(true);

        post("/api/password-resets", {email})
            .then(() => setIsSent(true))
            .catch((failure) => setError(failure.message))
            .finally(() => setIsSending(false));
    };

    const setSubmitted = (event: SubmitEvent) => {
        event.preventDefault();
        setSent();
    };

    return (
        <AuthLayout title="Forgot your password?" description="Enter your email and we'll send you a link to reset it.">
            {isSent ? (
                <p className="mt-6 rounded-xl border border-line bg-soft px-4 py-3.5 text-sm text-text">If there is an account for {email}, a link to reset its password is on the way.</p>
            ) : (
                <form onSubmit={setSubmitted} className="mt-6">
                    <TextInput type="email" placeholder="Email" icon={<FiMail />} value={email} onChangeText={setEmail} />
                    {!!error && <p className="mt-3 text-[13px] text-delete">{error}</p>}
                    <div className="mb-6" />
                    <input type="submit" hidden />
                    <Button onPress={setSent} isSmall isWide isDisabled={isSending}>Send reset link</Button>
                </form>
            )}
            <p className="mt-6 text-center text-[13px] text-text">
                <Link href={CONST.ROUTES.SIGN_IN} className="font-medium text-accent hover:text-ink">Back to sign in</Link>
            </p>
        </AuthLayout>
    );
}

ForgotPassword.displayName = "ForgotPassword";

export default ForgotPassword;
