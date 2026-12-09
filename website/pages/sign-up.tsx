import Link from "next/link";
import CONST from "@website/CONST";
import AuthLayout from "@components/AuthLayout";
import CredentialsForm from "@components/CredentialsForm";
import SocialButtons from "@components/SocialButtons";

function SignUp() {
    return (
        <AuthLayout title="Create your account" description="Select a method to sign up.">
            <SocialButtons />
            <CredentialsForm path="/api/accounts" submitLabel="Create account" sentMessage="Check your email for a link to verify your address and finish creating your account.">
                <div className="mb-6" />
            </CredentialsForm>
            <p className="mt-6 text-center text-[13px] text-text">
                Already have an account? <Link href={CONST.ROUTES.SIGN_IN} className="font-medium text-accent hover:text-ink">Sign in</Link>
            </p>
        </AuthLayout>
    );
}

SignUp.displayName = "SignUp";

export default SignUp;
