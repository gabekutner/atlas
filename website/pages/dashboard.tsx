import Head from "next/head";
import {useRouter} from "next/router";
import {useEffect, useState} from "react";
import CONST from "@website/CONST";
import post from "@website/libs/post";
import request from "@website/libs/request";
import DashboardLayout from "@components/DashboardLayout";
import ApiKeys from "@components/DashboardLayout/ApiKeys";
import KeyDialog from "@components/DashboardLayout/KeyDialog";
import NewProjectDialog from "@components/DashboardLayout/NewProjectDialog";
import ProjectSettings from "@components/DashboardLayout/ProjectSettings";
import type {CreatedProject, Project, Section} from "@components/DashboardLayout/types";
import {Button} from "@components/ui/button";

function Dashboard() {
    const router = useRouter();
    const [email, setEmail] = useState("");
    const [projects, setProjects] = useState<Project[]>();
    const [apiKey, setApiKey] = useState("");
    const [isCreating, setIsCreating] = useState(false);
    const [error, setError] = useState("");
    const project = projects?.find((listed) => listed.id === router.query.project) ?? projects?.[0];
    const section: Section = router.query.section === "settings" ? "settings" : "keys";
    const title = project ? (section === "settings" ? "Settings" : "API keys") : "Projects";

    const setLoaded = ([account, owned]: [{email: string}, Project[]]) => {
        setEmail(account.email);
        setProjects(owned);
    };

    const setProjectSelected = (id: string) => {
        router.replace({query: {project: id}});
    };

    const setSectionSelected = (selected: Section) => {
        router.replace({query: {project: project?.id, section: selected}});
    };

    const setCreating = () => {
        setError("");
        setIsCreating(true);
    };

    const setCreatingClosed = () => {
        setIsCreating(false);
    };

    const setProjectAdded = (created: CreatedProject) => {
        setProjects([...(projects ?? []), {id: created.id, name: created.name, created: new Date().toISOString()}]);
        setIsCreating(false);
        setApiKey(created.key);
        setProjectSelected(created.id);
    };

    const setProjectCreated = (name: string) => {
        setError("");

        post<CreatedProject>("/api/projects", {name})
            .then(setProjectAdded)
            .catch((failure) => setError(failure.message));
    };

    const setKeyRolled = () => {
        post<{key: string}>(`/api/projects/${project?.id}/key`)
            .then((rolled) => setApiKey(rolled.key));
    };

    const setKeyClosed = () => {
        setApiKey("");
    };

    const setProjectRemoved = () => {
        setProjects(projects?.filter((listed) => listed.id !== project?.id));
        router.replace({query: {}});
    };

    const setProjectDeleted = () => {
        request("DELETE", `/api/projects/${project?.id}`)
            .then(setProjectRemoved);
    };

    const setSignedOut = () => {
        request("DELETE", "/api/sessions")
            .then(() => router.push(CONST.ROUTES.HOME));
    };

    useEffect(() => {
        Promise.all([request<{email: string}>("GET", "/api/account"), request<Project[]>("GET", "/api/projects")])
            .then(setLoaded)
            .catch(() => router.replace(CONST.ROUTES.SIGN_IN));
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    if (!email || !projects) {
        return (
            <Head>
                <title>Dashboard</title>
            </Head>
        );
    }

    return (
        <DashboardLayout email={email} projects={projects} project={project} section={section} title={title} onProjectSelect={setProjectSelected} onSectionSelect={setSectionSelected} onProjectCreate={setCreating} onSignOut={setSignedOut}>
            <Head>
                <title>Dashboard</title>
            </Head>
            {!project && (
                <section className="rounded-xl border bg-card p-5">
                    <h2 className="text-sm font-medium text-white">No projects yet</h2>
                    <p className="mt-1 mb-4 text-sm text-muted-foreground">Every request belongs to a project, identified by the API key it carries.</p>
                    <Button onClick={setCreating}>New project</Button>
                </section>
            )}
            {!!project && section === "keys" && <ApiKeys key={project.id} project={project} onRoll={setKeyRolled} />}
            {!!project && section === "settings" && <ProjectSettings project={project} onDelete={setProjectDeleted} />}
            <NewProjectDialog key={String(isCreating)} isOpen={isCreating} error={error} onCreate={setProjectCreated} onClose={setCreatingClosed} />
            <KeyDialog apiKey={apiKey} onClose={setKeyClosed} />
        </DashboardLayout>
    );
}

Dashboard.displayName = "Dashboard";

export default Dashboard;
