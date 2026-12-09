import {useRouter} from "next/router";
import {FaGithub} from "react-icons/fa";
import {FcGoogle} from "react-icons/fc";
import Button from "./Button";

function SocialButtons() {
    const {query} = useRouter();

    const setGoogleStarted = () => {
        window.location.assign("/api/oauth/google");
    };

    const setGithubStarted = () => {
        window.location.assign("/api/oauth/github");
    };

    return (
        <>
            <div className="mt-6 grid grid-cols-2 gap-3 text-lg">
                <Button onPress={setGoogleStarted} isOutlined isSmall isWide>
                    <FcGoogle />
                    <span className="text-sm">Google</span>
                </Button>
                <Button onPress={setGithubStarted} isOutlined isSmall isWide>
                    <FaGithub />
                    <span className="text-sm">GitHub</span>
                </Button>
            </div>
            {!!query.error && <p className="mt-4 text-[13px] text-delete">{query.error === "link" ? "This link has expired. Sign in to get a new one." : "Signing in didn't work. Try again."}</p>}
            <div className="my-5 flex items-center gap-4 text-xs text-dim before:h-px before:flex-1 before:bg-line after:h-px after:flex-1 after:bg-line">or continue with email</div>
        </>
    );
}

SocialButtons.displayName = "SocialButtons";

export default SocialButtons;
