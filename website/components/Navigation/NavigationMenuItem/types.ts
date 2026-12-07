import type CONST from "@website/CONST";

type NavigationMenuItemProps = {
    /** The text shown in the sidebar */
    label: string;

    /** Where the item goes, either a section of the page or another site */
    href: string;

    /** THe HTTP verb shown before the label, for endpoints */
    verb?: keyof typeof CONST.HTTP_VERBS.COLORS;

    /** Whether the item gets a background while hovered */
    shouldHighlightOnHover?: boolean;
};

export default NavigationMenuItemProps
