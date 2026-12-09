import {GeistMono} from "geist/font/mono";
import {GeistSans} from "geist/font/sans";
import type {AppProps} from "next/app";
import WebsiteHeader from "@components/WebsiteHeader";
import "@styles/globals.css";

function App({Component, pageProps}: AppProps) {
    return (
        <div className={`${GeistSans.variable} ${GeistMono.variable} relative font-sans font-medium`}>
            <style jsx global>{`
                :root {
                    --font-geist-sans: ${GeistSans.style.fontFamily};
                    --font-geist-mono: ${GeistMono.style.fontFamily};
                }
            `}</style>
            <WebsiteHeader />
            <Component {...pageProps} />
        </div>
    );
}

App.displayName = "App";

export default App;
