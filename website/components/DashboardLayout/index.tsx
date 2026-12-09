import Link from "next/link";
import {BookOpen, KeyRound, Settings} from "lucide-react";
import type {ReactNode} from "react";
import CONST from "@website/CONST";
import {Breadcrumb, BreadcrumbItem, BreadcrumbList, BreadcrumbPage, BreadcrumbSeparator} from "@components/ui/breadcrumb";
import {Separator} from "@components/ui/separator";
import {Sidebar, SidebarContent, SidebarFooter, SidebarGroup, SidebarGroupLabel, SidebarHeader, SidebarInset, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarProvider, SidebarRail, SidebarTrigger} from "@components/ui/sidebar";
import AccountMenu from "./AccountMenu";
import ProjectSwitcher from "./ProjectSwitcher";
import type {Project, Section} from "./types";

type DashboardLayoutProps = {
    /** The email address of the signed-in account */
    email: string;

    /** Every project of the account */
    projects: Project[];

    /** The project the dashboard is showing */
    project?: Project;

    /** The section of the project the dashboard is showing */
    section: Section;

    /** The title of the section, shown after the project name */
    title: string;

    /** Called with the ID of the project that was picked */
    onProjectSelect: (id: string) => void;

    /** Called with the section that was picked */
    onSectionSelect: (section: Section) => void;

    /** Called when a new project is asked for */
    onProjectCreate: () => void;

    /** Called when signing out is picked */
    onSignOut: () => void;

    /** The content of the section */
    children: ReactNode;
};

function DashboardLayout({email, projects, project, section, title, onProjectSelect, onSectionSelect, onProjectCreate, onSignOut, children}: DashboardLayoutProps) {
    const setKeysSelected = () => {
        onSectionSelect("keys");
    };

    const setSettingsSelected = () => {
        onSectionSelect("settings");
    };

    return (
        <SidebarProvider>
            <Sidebar collapsible="icon">
                <SidebarHeader>
                    <ProjectSwitcher projects={projects} project={project} onSelect={onProjectSelect} onCreate={onProjectCreate} />
                </SidebarHeader>
                <SidebarContent>
                    {!!project && (
                        <SidebarGroup>
                            <SidebarGroupLabel>Project</SidebarGroupLabel>
                            <SidebarMenu>
                                <SidebarMenuItem>
                                    <SidebarMenuButton isActive={section === "keys"} onClick={setKeysSelected} tooltip="API keys">
                                        <KeyRound />
                                        <span>API keys</span>
                                    </SidebarMenuButton>
                                </SidebarMenuItem>
                                <SidebarMenuItem>
                                    <SidebarMenuButton isActive={section === "settings"} onClick={setSettingsSelected} tooltip="Settings">
                                        <Settings />
                                        <span>Settings</span>
                                    </SidebarMenuButton>
                                </SidebarMenuItem>
                            </SidebarMenu>
                        </SidebarGroup>
                    )}
                    <SidebarGroup className="mt-auto">
                        <SidebarMenu>
                            <SidebarMenuItem>
                                <SidebarMenuButton asChild tooltip="Docs">
                                    <Link href={CONST.ROUTES.DOCS}>
                                        <BookOpen />
                                        <span>Docs</span>
                                    </Link>
                                </SidebarMenuButton>
                            </SidebarMenuItem>
                        </SidebarMenu>
                    </SidebarGroup>
                </SidebarContent>
                <SidebarFooter>
                    <AccountMenu email={email} onSignOut={onSignOut} />
                </SidebarFooter>
                <SidebarRail />
            </Sidebar>
            <SidebarInset>
                <header className="flex h-16 shrink-0 items-center gap-2 px-4">
                    <SidebarTrigger className="-ml-1" />
                    <Separator orientation="vertical" className="mr-2 data-[orientation=vertical]:h-4" />
                    <Breadcrumb>
                        <BreadcrumbList>
                            {!!project && <BreadcrumbItem>{project.name}</BreadcrumbItem>}
                            {!!project && <BreadcrumbSeparator />}
                            <BreadcrumbItem>
                                <BreadcrumbPage>{title}</BreadcrumbPage>
                            </BreadcrumbItem>
                        </BreadcrumbList>
                    </Breadcrumb>
                </header>
                <main className="flex max-w-[760px] flex-1 flex-col gap-4 p-4 pt-2 lg:px-8">
                    <h1 className="mb-2 text-2xl font-semibold tracking-tight text-white">{title}</h1>
                    {children}
                </main>
            </SidebarInset>
        </SidebarProvider>
    );
}

DashboardLayout.displayName = "DashboardLayout";

export default DashboardLayout;
