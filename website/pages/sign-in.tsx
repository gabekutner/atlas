import Link from "next/link";
import CONST from "@website/CONST";
import AuthLayout from "@components/AuthLayout";
import CredentialsForm from "@components/CredentialsForm";
import SocialButtons from "@components/SocialButtons";

function SignIn() {
    return (
        <AuthLayout title="Sign in to your account" description="Welcome back! Select a method to sign in.">
            <SocialButtons />
            <CredentialsForm path="/api/sessions" submitLabel="Sign in">
                <div className="mt-4 mb-6 flex items-center justify-between text-[13px] text-text">
                    <label className="flex cursor-pointer items-center gap-2">
                        <input type="checkbox" defaultChecked className="h-3.5 w-3.5 accent-accent" />
                        Remember me
                    </label>
                    <Link href={CONST.ROUTES.FORGOT_PASSWORD} className="font-medium text-accent hover:text-ink">Forgot password?</Link>
                </div>
            </CredentialsForm>
            <p className="mt-6 text-center text-[13px] text-text">
                Don&apos;t have an account? <Link href={CONST.ROUTES.SIGN_UP} className="font-medium text-accent hover:text-ink">Create an account</Link>
            </p>
        </AuthLayout>
    );
}

SignIn.displayName = "SignIn";

export default SignIn;
