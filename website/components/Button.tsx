import Link from "next/link";
import {useRouter} from "next/router";
import {useState} from "react";
import type {MouseEvent, ReactNode} from "react";

type ButtonProps = {
    /** Where the button goes */
    href?: string;

    /** What the button does once its press animation ends */
    onPress?: () => void;

    /** The content of the button */
    children: ReactNode;

    /** Whether the button is an outline with no fill */
    isOutlined?: boolean;

    /** Whether the button is the smaller size used in the header */
    isSmall?: boolean;

    /** Whether the button fills the width it is given */
    isWide?: boolean;

    /** Whether the button can't be pressed */
    isDisabled?: boolean;
};

function Button({href, onPress, children, isOutlined = false, isSmall = false, isWide = false, isDisabled = false}: ButtonProps) {
    const router = useRouter();
    const [isPressed, setIsPressed] = useState(false);
    const className = `inline-flex cursor-pointer items-center justify-center gap-2.5 rounded-full font-semibold whitespace-nowrap disabled:cursor-default disabled:opacity-60 ${isPressed ? "animate-press" : ""} ${isWide ? "w-full" : ""} ${isSmall ? "h-9 px-4 text-sm" : "h-11 px-[22px] text-[15px]"} ${isOutlined ? "border border-white/30 text-white" : "bg-white text-panel"}`;

    const setPressed = (event: MouseEvent<HTMLElement>) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey) {
            return;
        }

        event.preventDefault();
        setIsPressed(true);
    };

    const setReleased = () => {
        setIsPressed(false);
        onPress?.();

        if (href) {
            router.push(href);
        }
    };

    if (!href) {
        return (
            <button type="button" disabled={isDisabled} onClick={setPressed} onAnimationEnd={setReleased} className={className}>
                {children}
            </button>
        );
    }

    return (
        <Link href={href} onClick={setPressed} onAnimationEnd={setReleased} className={className}>
            {children}
        </Link>
    );
}

Button.displayName = "Button";

export default Button;
