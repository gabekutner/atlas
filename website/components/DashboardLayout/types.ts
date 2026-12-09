type Project = {
    /** The ID of the project */
    id: string;

    /** The name the project was given */
    name: string;

    /** When the project was created, as an ISO 8601 timestamp */
    created: string;
};

type CreatedProject = Project & {
    /** The API key of the project, which the server only gives once */
    key: string;
};

type Section = "keys" | "settings";

export type {CreatedProject, Project, Section};
