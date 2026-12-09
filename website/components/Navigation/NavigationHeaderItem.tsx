import Link from "next/link";
import {useRouter} from "next/router";

type NavigationHeaderItemProps = {
    /** The text of the link */
    label: string;

    /** Where the link goes */
    href: string;
};

function NavigationHeaderItem({label, href}: NavigationHeaderItemProps) {
    const {pathname} = useRouter();
    const isActive = pathname === href;
    const isExternal = href.startsWith("http");

    return (
        <Link href={href} target={isExternal ? "_blank" : undefined} rel={isExternal ? "noreferrer" : undefined} aria-current={isActive ? "page" : undefined} className={`relative flex h-full items-center text-[14.5px] transition-colors duration-300 after:absolute after:inset-x-0 after:bottom-3 after:h-0.5 after:origin-left after:rounded-full after:bg-accent after:transition-transform after:duration-300 hover:text-ink ${isActive ? "text-ink after:scale-x-100" : "after:scale-x-0"}`}>
            {label}
        </Link>
    );
}

NavigationHeaderItem.displayName = "NavigationHeaderItem";

export default NavigationHeaderItem;
