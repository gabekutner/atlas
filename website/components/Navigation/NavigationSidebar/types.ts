import type NavigationMenuItemProps from "@components/Navigation/NavigationMenuItem/types";

type NavigationMenuItemGroupProps = {
    /** The heading above the group's items */
    title: string;

    /** The items listed under the heading */
    items: NavigationMenuItemProps[];
};

type NavigationSidebarProps = {
    /** The groups of items the sidebar lists */
    menuItems: NavigationMenuItemGroupProps[];
};

export type {NavigationMenuItemGroupProps, NavigationSidebarProps};
