import {Head, Html, Main, NextScript} from "next/document";

function Document() {
    return (
        <Html lang="en">
            <Head />
            <body className="antialiased">
                <Main />
                <NextScript />
            </body>
        </Html>
    );
}

Document.displayName = "Document";

export default Document;
