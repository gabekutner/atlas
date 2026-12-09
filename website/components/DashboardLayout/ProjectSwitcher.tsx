import {ChevronsUpDown, Plus} from "lucide-react";
import {DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger} from "@components/ui/dropdown-menu";
import {SidebarMenu, SidebarMenuButton, SidebarMenuItem, useSidebar} from "@components/ui/sidebar";
import type {Project} from "./types";

type ProjectSwitcherProps = {
    /** Every project of the account */
    projects: Project[];

    /** The project the dashboard is showing */
    project?: Project;

    /** Called with the ID of the project that was picked */
    onSelect: (id: string) => void;

    /** Called when a new project is asked for */
    onCreate: () => void;
};

function ProjectSwitcher({projects, project, onSelect, onCreate}: ProjectSwitcherProps) {
    const {isMobile} = useSidebar();

    return (
        <SidebarMenu>
            <SidebarMenuItem>
                <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                        <SidebarMenuButton size="lg" className="data-[state=open]:bg-sidebar-accent data-[state=open]:text-sidebar-accent-foreground">
                            <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-sidebar-primary text-sm font-semibold text-sidebar-primary-foreground">{project ? project.name[0].toUpperCase() : <Plus className="size-4" />}</div>
                            <div className="grid flex-1 text-left text-sm leading-tight">
                                <span className="truncate font-medium text-white">{project ? project.name : "New project"}</span>
                                {!!project && <span className="truncate font-mono text-xs text-muted-foreground">{project.id}</span>}
                            </div>
                            <ChevronsUpDown className="ml-auto" />
                        </SidebarMenuButton>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent className="w-(--radix-dropdown-menu-trigger-width) min-w-56 rounded-lg" align="start" side={isMobile ? "bottom" : "right"} sideOffset={4}>
                        <DropdownMenuLabel className="text-xs text-muted-foreground">Projects</DropdownMenuLabel>
                        {projects.map((listed) => (
                            <DropdownMenuItem key={listed.id} onSelect={() => onSelect(listed.id)} className="gap-2 p-2">
                                <div className="flex size-6 items-center justify-center rounded-md border text-xs">{listed.name[0].toUpperCase()}</div>
                                <span className="truncate">{listed.name}</span>
                            </DropdownMenuItem>
                        ))}
                        {projects.length > 0 && <DropdownMenuSeparator />}
                        <DropdownMenuItem onSelect={onCreate} className="gap-2 p-2">
                            <div className="flex size-6 items-center justify-center rounded-md border"><Plus className="size-4" /></div>
                            <span className="font-medium text-muted-foreground">New project</span>
                        </DropdownMenuItem>
                    </DropdownMenuContent>
                </DropdownMenu>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}

ProjectSwitcher.displayName = "ProjectSwitcher";

export default ProjectSwitcher;
