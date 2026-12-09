const CONST = {
    CODE_COPIED_DURATION: 1500,
    HIDDEN_CREDENTIAL: "••••••••••••••••••••••••••••••••",
    API_URL: "https://atlas-production-f3772702.up.railway.app",
    GITHUB_URL: "https://github.com/gabekutner/atlas",

    HERO_ROUTE: {
        ACCELERATION: 12,
        STOP_DURATION: 0.4,
    },

    ROUTES: {
        HOME: "/",
        DOCS: "/docs",
        PRICING: "/pricing",
        SIGN_IN: "/sign-in",
        SIGN_UP: "/sign-up",
        FORGOT_PASSWORD: "/forgot-password",
        RESET_PASSWORD: "/reset-password",
        DASHBOARD: "/dashboard",
    },

    HTTP_VERBS: {
        POST: "POST",
        GET: "GET",
        DEL: "DEL",
        WS: "WS",
        COLORS: {
            POST: "test-post",
            GET: "text-get",
            DEL: "text-delete",
            WS: "text-socket",
        },
    },

    CODE_LANGUAGES: {
        CURL: "cURL",
        RUBY: "Ruby",
        PYTHON: "Python",
        PHP: "PHP",
        JAVA: "Java",
        NODE: "Node.js",
        GO: "Go",
        DOTNET: ".NET",
        REACT_NATIVE: "React Native",
    },

    CODE_GRAMMARS: {
        cURL: "bash",
        Ruby: "ruby",
        Python: "python",
        PHP: "php",
        Java: "java",
        "Node.js": "javascript",
        Go: "go",
        ".NET": "csharp",
        "React Native": "tsx",
    },
} as const;

export default CONST;
