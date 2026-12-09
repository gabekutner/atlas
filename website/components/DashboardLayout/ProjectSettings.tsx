import {Trash2} from "lucide-react";
import {useState} from "react";
import {Button} from "@components/ui/button";
import ConfirmDialog from "./ConfirmDialog";
import type {Project} from "./types";

type ProjectSettingsProps = {
    /** The project the settings belong to */
    project: Project;

    /** Called when deleting the project is confirmed */
    onDelete: () => void;
};

function ProjectSettings({project, onDelete}: ProjectSettingsProps) {
    const [isDeleting, setIsDeleting] = useState(false);

    const setDeleting = () => {
        setIsDeleting(true);
    };

    const setDeletingClosed = () => {
        setIsDeleting(false);
    };

    const setDeleteConfirmed = () => {
        setIsDeleting(false);
        onDelete();
    };

    return (
        <>
            <section className="flex items-center justify-between gap-4 rounded-xl border bg-card p-5">
                <div>
                    <h2 className="text-sm font-medium text-white">Delete project</h2>
                    <p className="mt-1 text-sm text-muted-foreground">The API key and secret key stop working.</p>
                </div>
                <Button variant="destructive" onClick={setDeleting}>
                    <Trash2 />
                    Delete project
                </Button>
            </section>
            <ConfirmDialog isOpen={isDeleting} title={`Delete ${project.name}?`} description="The API key and secret key stop working. This can't be undone." confirmLabel="Delete project" onConfirm={setDeleteConfirmed} onClose={setDeletingClosed} />
        </>
    );
}

ProjectSettings.displayName = "ProjectSettings";

export default ProjectSettings;
