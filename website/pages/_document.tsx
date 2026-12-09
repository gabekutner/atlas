import {Head, Html, Main, NextScript} from "next/document";

function Document() {
    return (
        <Html lang="en" className="dark">
            <Head />
            <body className="font-sans font-medium antialiased">
                <Main />
                <NextScript />
            </body>
        </Html>
    );
}

Document.displayName = "Document";

export default Document;
