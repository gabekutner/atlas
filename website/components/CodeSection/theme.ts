import type {PrismTheme} from "prism-react-renderer";

const theme: PrismTheme = {
    plain: {
        color: "var(--color-code)", 
        backgroundColor: "transparent",
    },
    styles: [
        {
            types: ["comment"],
            style: {color: "var(--color-code-comment)"},
        },
        {
            types: ["keyword", "operator"],
            style: {color: "var(--color-code-keyword)"},
        },
        {
            types: ["string", "char", "attr-value"], 
            style: {color: "var(--color-code-string)"},
        },
        {
            types: ["function"], 
            style: {color: "var(--color-code-function)"},
        },
        {
            types: ["number", "boolean", "constant", "builtin", "property", "attr-name"], 
            style: {color: "var(--color-code-constant)"},
        },
        {
            types: ["variable", "parameter"], 
            style: {color: "var(--color-code-variable)"},
        },
    ],
};

export default theme;
