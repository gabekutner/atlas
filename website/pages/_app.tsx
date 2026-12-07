import {GeistMono} from "geist/font/mono";
import {GeistSans} from "geist/font/sans";
import type {AppProps} from "next/app";
import "@styles/globals.css";

function App({Component, pageProps}: AppProps) {
    return (
        <div className={`${GeistSans.variable} ${GeistMono.variable} font-sans font-medium`}>
            <Component {...pageProps} />
        </div>
    );
}

App.displayName = "App";

export default App;
