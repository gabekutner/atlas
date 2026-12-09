import Head from "next/head";
import Link from "next/link";
import type {ReactNode} from "react";
import {FiArrowLeft} from "react-icons/fi";
import CONST from "@website/CONST";
import HeroMap from "@components/HeroMap";
import ReactNativeAtlasLogo from "@components/ReactNativeAtlasLogo";
import {roads, route} from "./route";

type AuthLayoutProps = {
    /** The heading of the page, also used as the title of the browser tab */
    title: string;

    /** The line under the heading */
    description: string;

    /** The form under the description */
    children: ReactNode;
};

function AuthLayout({title, description, children}: AuthLayoutProps) {
    return (
        <>
            <Head>
                <title>{title}</title>
            </Head>
            <main className="flex min-h-dvh items-center justify-center bg-black/30 p-5">
                <div className="grid w-full max-w-[900px] overflow-hidden rounded-3xl border border-line bg-page lg:h-[600px] lg:grid-cols-2">
                    <div className="relative flex items-center justify-center px-6 py-16">
                        <Link href={CONST.ROUTES.HOME} className="absolute top-6 left-7 flex items-center gap-1.5 text-[13px] text-on-panel-dim hover:text-ink">
                            <FiArrowLeft />
                            Back to home
                        </Link>
                        <div className="w-full max-w-[320px] text-ink">
                            <ReactNativeAtlasLogo />
                            <h1 className="mt-7 text-2xl font-semibold tracking-tight">{title}</h1>
                            <p className="mt-1.5 text-sm text-text">{description}</p>
                            {children}
                        </div>
                    </div>
                    <div className="relative hidden overflow-hidden border-l border-line lg:block">
                        <HeroMap image="/auth-map.svg" viewBox="490 20 600 800" route={route} roads={roads} isSimple />
                        <div className="absolute inset-x-0 bottom-0 bg-linear-to-t from-page from-50% to-transparent px-10 pt-20 pb-9 text-center">
                            <h2 className="text-xl font-semibold tracking-tight text-ink">Live locations, matched to the road.</h2>
                            <p className="mt-2 text-sm leading-relaxed">Report each location your backend receives. Atlas cleans it, smooths it, and matches it to a road.</p>
                            <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer" className="mt-4 inline-block text-[11px] text-dim hover:text-ink">© OpenStreetMap contributors</a>
                        </div>
                    </div>
                </div>
            </main>
        </>
    );
}

AuthLayout.displayName = "AuthLayout";

export default AuthLayout;
