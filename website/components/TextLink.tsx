import type {ReactNode} from "react";

type TextLinkProps = {
    /** Where the link goes */
    href: string;

    /** The text of the link */
    children: ReactNode;
};

function TextLink({href, children}: TextLinkProps) {
    const isExternal = !href.startsWith("#");

    return (
        <a href={href} target={isExternal ? "_blank" : undefined} rel={isExternal ? "noreferrer" : undefined} className="font-medium text-accent hover:text-ink">
            {children}
        </a>
    );
}

TextLink.displayName = "TextLink";

export default TextLink;
