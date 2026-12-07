import CONST from "@website/CONST";
import type NavigationMenuItemProps from "./types";

function NavigationMenuItem({label, href, verb, shouldHighlightOnHover = false}: NavigationMenuItemProps) {
    return (
        <a href={href} className={`flex items-center rounded-md px-2.5 py-[5px] text-sm text-text hover:text-ink ${shouldHighlightOnHover ? "hover:bg-soft" : ""}`}>
            {!!verb && <span className={`w-[42px] font-mono text-[10.5px] font-semibold ${CONST.HTTP_VERBS.COLORS[verb]}`}>{verb}</span>}
            {label}
        </a>
    );
}

NavigationMenuItem.displayName = "NavigationMenuItem";

export default NavigationMenuItem;
