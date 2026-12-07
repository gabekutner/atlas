import NavigationMenuItem from "@components/Navigation/NavigationMenuItem";
import type {NavigationSidebarProps} from "./types";

function NavigationSidebar({menuItems}: NavigationSidebarProps) {
    return (
        <nav className="sticky top-[60px] h-[calc(100vh-60px)] w-64 flex-none overflow-y-auto border-r border-line px-[18px] py-7">
            {menuItems.map((group) => (
                <div key={group.title} className="mb-[22px]">
                    <p className="mb-1.5 px-2.5 text-[12.5px] font-medium text-dim">{group.title}</p>
                    {group.items.map((item) => (
                        <NavigationMenuItem 
                            key={item.href} 
                            label={item.label} 
                            href={item.href} 
                            verb={item.verb} 
                            shouldHighlightOnHover
                        />
                    ))}
                </div>
            ))}
        </nav>
    );
}

NavigationSidebar.displayName = "NavigationSidebar";

export default NavigationSidebar;
