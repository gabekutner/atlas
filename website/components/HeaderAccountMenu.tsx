import {useRouter} from "next/router";
import {ChevronDown, LayoutDashboard, LogOut} from "lucide-react";
import CONST from "@website/CONST";
import {DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger} from "@components/ui/dropdown-menu";

type HeaderAccountMenuProps = {
    /** The email address of the signed-in account */
    email: string;

    /** Called when signing out is picked */
    onSignOut: () => void;
};

function HeaderAccountMenu({email, onSignOut}: HeaderAccountMenuProps) {
    const router = useRouter();

    const setDashboardOpened = () => {
        router.push(CONST.ROUTES.DASHBOARD);
    };

    return (
        <DropdownMenu>
            <DropdownMenuTrigger className="flex h-9 cursor-pointer items-center gap-2.5 text-sm text-white outline-none">
                <span className="flex size-7 items-center justify-center rounded-full bg-white text-[13px] font-semibold text-panel">{email[0].toUpperCase()}</span>
                <span className="max-w-[220px] truncate">{email}</span>
                <ChevronDown className="size-4 text-on-panel-dim" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" sideOffset={8} className="min-w-56 rounded-lg">
                <DropdownMenuItem onSelect={setDashboardOpened}>
                    <LayoutDashboard />
                    Dashboard
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={onSignOut}>
                    <LogOut />
                    Sign out
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

HeaderAccountMenu.displayName = "HeaderAccountMenu";

export default HeaderAccountMenu;
